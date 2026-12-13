use std::{
    net::SocketAddr,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use russh::{
    Channel,
    client::{ChannelOpenHandle, Msg},
};
use tokio::{
    io::{self, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    sync::Semaphore,
    time::timeout,
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TrafficCounters {
    pub bytes_up: u64,
    pub bytes_down: u64,
    pub active_channels: usize,
}

pub(super) struct Forwarding {
    target: SocketAddr,
    enabled_port: AtomicU16,
    accepted: AtomicUsize,
    active_channels: Arc<AtomicUsize>,
    bytes_up: Arc<AtomicU64>,
    bytes_down: Arc<AtomicU64>,
    permits: Arc<Semaphore>,
    stop: CancellationToken,
    tasks: TaskTracker,
}

impl Forwarding {
    pub fn new(target: SocketAddr) -> Self {
        Self {
            target,
            enabled_port: AtomicU16::new(0),
            accepted: AtomicUsize::new(0),
            active_channels: Arc::new(AtomicUsize::new(0)),
            bytes_up: Arc::new(AtomicU64::new(0)),
            bytes_down: Arc::new(AtomicU64::new(0)),
            permits: Arc::new(Semaphore::new(64)),
            stop: CancellationToken::new(),
            tasks: TaskTracker::new(),
        }
    }

    pub fn enable(&self, port: u16) {
        self.enabled_port.store(port, Ordering::Release);
    }

    pub fn disable(&self) {
        self.enabled_port.store(0, Ordering::Release);
        self.stop.cancel();
    }

    pub fn is_enabled_for(&self, port: u32) -> bool {
        port != 0
            && port == u32::from(self.enabled_port.load(Ordering::Acquire))
            && !self.stop.is_cancelled()
    }

    pub fn accepted(&self) -> usize {
        self.accepted.load(Ordering::Relaxed)
    }

    pub fn traffic(&self) -> TrafficCounters {
        TrafficCounters {
            bytes_up: self.bytes_up.load(Ordering::Relaxed),
            bytes_down: self.bytes_down.load(Ordering::Relaxed),
            active_channels: self.active_channels.load(Ordering::Relaxed),
        }
    }

    pub fn spawn_bridge(self: &Arc<Self>, channel: Channel<Msg>, reply: ChannelOpenHandle) {
        let Ok(permit) = self.permits.clone().try_acquire_owned() else {
            return;
        };
        let forwarding = Arc::clone(self);
        self.tasks.spawn(async move {
            let _permit = permit;
            let connect = timeout(
                Duration::from_secs(3),
                TcpStream::connect(forwarding.target),
            );
            let local = tokio::select! {
                biased;
                _ = forwarding.stop.cancelled() => return,
                result = connect => match result {
                    Ok(Ok(local)) => local,
                    _ => return,
                },
            };
            if forwarding.stop.is_cancelled() {
                return;
            }
            tokio::select! {
                biased;
                _ = forwarding.stop.cancelled() => return,
                _ = reply.accept() => {},
            }
            forwarding.accepted.fetch_add(1, Ordering::Relaxed);
            let _active = ActiveChannelGuard::new(&forwarding.active_channels);
            bridge(
                channel,
                local,
                &forwarding.stop,
                Arc::clone(&forwarding.bytes_up),
                Arc::clone(&forwarding.bytes_down),
            )
            .await;
        });
    }

    pub async fn wait_for_tasks(&self) {
        self.tasks.close();
        self.tasks.wait().await;
    }
}

struct ActiveChannelGuard<'a>(&'a AtomicUsize);

impl<'a> ActiveChannelGuard<'a> {
    fn new(counter: &'a AtomicUsize) -> Self {
        counter.fetch_add(1, Ordering::Relaxed);
        Self(counter)
    }
}

impl Drop for ActiveChannelGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

struct CountingWriter<W> {
    inner: W,
    counter: Arc<AtomicU64>,
}

impl<W> CountingWriter<W> {
    fn new(inner: W, counter: Arc<AtomicU64>) -> Self {
        Self { inner, counter }
    }
}

impl<W: AsyncWrite + Unpin> AsyncWrite for CountingWriter<W> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let poll = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let Poll::Ready(Ok(n)) = &poll
            && *n > 0
        {
            self.counter.fetch_add(*n as u64, Ordering::Relaxed);
        }
        poll
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

async fn bridge(
    channel: Channel<Msg>,
    mut local: TcpStream,
    stop: &CancellationToken,
    bytes_up: Arc<AtomicU64>,
    bytes_down: Arc<AtomicU64>,
) {
    let (mut read, write) = channel.split();
    let (mut local_read, local_write) = local.split();
    let mut ssh_read = std::pin::pin!(read.make_reader());
    let ssh_write = std::pin::pin!(write.make_writer());
    let mut local_sink = CountingWriter::new(local_write, bytes_up);
    let mut ssh_sink = CountingWriter::new(ssh_write, bytes_down);
    let remote_to_local = async {
        io::copy(&mut ssh_read, &mut local_sink).await?;
        local_sink.shutdown().await
    };
    let local_to_remote = async {
        io::copy(&mut local_read, &mut ssh_sink).await?;
        ssh_sink.flush().await?;
        write.eof().await.map_err(io::Error::other)
    };
    tokio::select! {
        _ = stop.cancelled() => {},
        _ = async { tokio::try_join!(remote_to_local, local_to_remote) } => {},
    }
    let _ = timeout(Duration::from_secs(2), write.close()).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn counting_writer_and_active_guard_track_bytes_and_channels() {
        let up = Arc::new(AtomicU64::new(0));
        let mut sink = CountingWriter::new(Vec::<u8>::new(), Arc::clone(&up));
        sink.write_all(b"hello tunnel").await.unwrap();
        sink.flush().await.unwrap();
        assert_eq!(up.load(Ordering::Relaxed), 12);

        let channels = AtomicUsize::new(0);
        {
            let _guard = ActiveChannelGuard::new(&channels);
            assert_eq!(channels.load(Ordering::Relaxed), 1);
        }
        assert_eq!(channels.load(Ordering::Relaxed), 0);
    }
}
