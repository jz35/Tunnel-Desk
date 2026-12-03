#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use keyring_core::{Entry, Error};
    use uuid::Uuid;
    use zeroize::Zeroizing;

    keyring_core::set_default_store(windows_native_keyring_store::Store::new()?);
    let account = Uuid::new_v4().to_string();
    let entry = Entry::new("TunnelDesk.P0.Test", &account)?;
    let expected = Zeroizing::new(Uuid::new_v4().to_string());
    entry
        .set_password(&expected)
        .context("Writing temporary credential failed")?;
    let readback = entry.get_password().map(Zeroizing::new);
    entry
        .delete_credential()
        .context("Could not delete temporary credential")?;
    ensure!(
        matches!(entry.get_password(), Err(Error::NoEntry)),
        "Temporary credential was not removed"
    );
    ensure!(
        *readback.context("Reading temporary credential failed")? == *expected,
        "Credential readback did not match"
    );
    println!("PASS Windows Credential Manager write, read, and delete");
    Ok(())
}

#[cfg(not(windows))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("This credential probe requires Windows")
}
