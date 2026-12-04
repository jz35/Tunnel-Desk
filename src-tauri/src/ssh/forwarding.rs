use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU16, AtomicUsize, Ordering},
    },
    time::Duration,
};

use russh::{
    Channel,
    client::{ChannelOpenHandle, Msg},
};
use tokio::{
    io::{self, AsyncWriteExt},
    net::TcpStream,
    sync::Semaphore,
    time::timeout,
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

pub(super) struct Forwarding {
    target: SocketAddr,
    enabled_port: AtomicU16,
    accepted: AtomicUsize,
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
            bridge(channel, local, &forwarding.stop).await;
        });
    }

    pub async fn wait_for_tasks(&self) {
        self.tasks.close();
        self.tasks.wait().await;
    }
}

async fn bridge(channel: Channel<Msg>, mut local: TcpStream, stop: &CancellationToken) {
    let (mut read, write) = channel.split();
    let (mut local_read, mut local_write) = local.split();
    let mut ssh_read = std::pin::pin!(read.make_reader());
    let mut ssh_write = std::pin::pin!(write.make_writer());
    let remote_to_local = async {
        io::copy(&mut ssh_read, &mut local_write).await?;
        local_write.shutdown().await
    };
    let local_to_remote = async {
        io::copy(&mut local_read, &mut ssh_write).await?;
        write.eof().await.map_err(io::Error::other)
    };
    tokio::select! {
        _ = stop.cancelled() => {},
        _ = async { tokio::try_join!(remote_to_local, local_to_remote) } => {},
    }
    let _ = timeout(Duration::from_secs(2), write.close()).await;
}
