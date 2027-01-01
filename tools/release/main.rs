//! Build and verify local packages. Publishing and activation are separate operations.
#[path = "../../src/updates/archive.rs"]
mod archive;
mod assemble;
#[path = "../../src/updates/channel.rs"]
mod channel;
#[cfg_attr(windows, path = "../../src/updates/crypto.rs")]
#[cfg_attr(unix, path = "../../src/updates/unix/crypto.rs")]
mod crypto;
mod pack;
#[cfg(windows)]
mod sign;
#[cfg(windows)]
mod windows;
mod windows_zip;

use channel::Channel;
use std::{env, fs, io, path::Path};
type Result<T> = io::Result<T>;
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

const USAGE: &str = "snapper-release pack CHANNEL NOTICES|--candidate
snapper-release pack windows-x64 NOTICES --authenticode THUMBPRINT TIMESTAMP_URL
snapper-release msix windows-x64 NOTICES|--candidate [--identity PARTNER_JSON]
snapper-release inspect CHANNEL DIRECTORY
snapper-release sign CHANNEL DIRECTORY
snapper-release assemble DIRECTORY
snapper-release media-candidate windows-x64 FFMPEG_VENDOR_ZIP [--msix]
snapper-release check-key
snapper-release init-key (unpinned initial setup only)
Channels: windows-x64, macos-arm64, macos-x64, linux-x64";

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    #[cfg(windows)]
    if args.len() == 1 && args[0] == "init-key" {
        return sign::initialize();
    }
    #[cfg(windows)]
    if args.len() == 1 && args[0] == "check-key" {
        return sign::check_key();
    }
    #[cfg(windows)]
    if let [action, id, notice, options @ ..] = &args[..] {
        if id == "windows-x64" && action == "media-candidate" {
            let msix = match options {
                [] => false,
                [flag] if flag == "--msix" => true,
                _ => return Err(io::Error::other(USAGE)),
            };
            return windows::media::bundle(Path::new(notice), msix);
        }
        if id == "windows-x64" && (action == "pack" || action == "msix") {
            return windows::build(action == "msix", Path::new(notice), options);
        }
    }
    if let [action, dir] = &args[..] {
        if action == "assemble" {
            return assemble::collect(Path::new(dir));
        }
    }
    let [action, id, value] = &args[..] else {
        return Err(io::Error::other(USAGE));
    };
    let channel = [Channel::WINDOWS, Channel::LINUX, Channel::MAC_ARM, Channel::MAC_INTEL]
        .into_iter()
        .find(|c| *id == c.id)
        .ok_or_else(invalid)?;
    #[cfg(unix)]
    if action == "pack" {
        return pack::build(channel, Path::new(value));
    }
    if action != "inspect" && action != "sign" {
        return Err(io::Error::other(USAGE));
    }
    let dir = Path::new(value);
    let path = dir.join(format!("{}.zip", channel.stem));
    if !path.is_file() || path.metadata()?.len() > archive::MAX_SIZE as u64 {
        return Err(invalid());
    }
    let bytes = fs::read(path)?;
    let exe = if channel == Channel::WINDOWS {
        windows_zip::inspect(&bytes, false, |_, _| Ok(()))?
    } else {
        archive::inspect(channel, VERSION, &bytes, |_, _| Ok(()))?
    };
    let hash = archive::digest(&bytes);
    let message = channel.message(VERSION, bytes.len(), &hash, &exe);
    if action == "inspect" {
        println!("{message}");
        return Ok(());
    }
    #[cfg(windows)]
    if action == "sign" && Channel::native() == Channel::WINDOWS {
        use std::io::Write;
        let expected = format!("{hash}  {}.zip", channel.stem);
        if fs::read_to_string(dir.join("SHA256SUMS.txt"))?.trim() != expected {
            return Err(io::Error::other("Package checksum mismatch"));
        }
        let signature = sign::signature(message.as_bytes())?;
        crypto::verify(message.as_bytes(), &signature)?;
        crypto::matches(&bytes, &hash)?;
        let feed = serde_json::json!({
            "version": VERSION, "size": bytes.len(), "sha256": hash, "exe_sha256": exe, "signature": signature,
        });
        let mut output = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut output, &feed)?;
        output.flush()?;
        output.persist_noclobber(dir.join(format!("{}.json", channel.id))).map_err(|e| e.error)?;
        return Ok(());
    }
    Err(io::Error::other("Pack on the target OS. Sign on the release Windows account."))
}
