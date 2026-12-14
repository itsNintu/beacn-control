//! Only the vendor interfaces are claimed. The sound card stays with ALSA.
use anyhow::{Context, Result, ensure};
use rusb::{DeviceHandle, GlobalContext, TransferType};
use std::time::Duration;

const VID: u16 = 0x33ae;
const OUT: u8 = 0x03;
const IN: u8 = 0x83;
const IO_WAIT: Duration = Duration::from_millis(2000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Model {
    Mic = 1,
    Mix = 4,
}

impl Model {
    pub fn location(self) -> Option<(u8, u8)> {
        rusb::devices()
            .ok()?
            .iter()
            .find(|d| {
                d.device_descriptor()
                    .is_ok_and(|desc| (desc.vendor_id(), desc.product_id()) == (VID, self as u16))
            })
            .map(|d| (d.bus_number(), d.address()))
    }
    fn interface(self) -> u8 {
        match self {
            Self::Mic => 3,
            Self::Mix => 0,
        }
    }
}

pub struct Link {
    handle: DeviceHandle<GlobalContext>,
    model: Model,
    pub version: u32,
}

impl Link {
    pub fn open(model: Model) -> Result<Self> {
        let dev = rusb::devices()?
            .iter()
            .find(|d| {
                d.device_descriptor()
                    .is_ok_and(|desc| (desc.vendor_id(), desc.product_id()) == (VID, model as u16))
            })
            .with_context(|| format!("BEACN {model:?} disconnected"))?;
        let interface = model.interface();
        let cfg = dev.active_config_descriptor()?;
        let alt = cfg
            .interfaces()
            .find(|i| i.number() == interface)
            .and_then(|i| {
                i.descriptors()
                    .find(|a| a.setting_number() == 1 && a.class_code() == 0xff)
            })
            .context("Unsupported USB interface")?;
        let (transfer, out_size, in_size) = match model {
            Model::Mic => (TransferType::Bulk, 512, 512),
            Model::Mix => (TransferType::Interrupt, 1024, 64),
        };
        for (endpoint, size) in [(OUT, out_size), (IN, in_size)] {
            ensure!(
                alt.endpoint_descriptors().any(|ep| ep.address() == endpoint
                    && ep.transfer_type() == transfer
                    && ep.max_packet_size() == size),
                "Unexpected BEACN {model:?} endpoint"
            );
        }
        let handle = dev.open().context("USB access denied")?;
        handle
            .claim_interface(interface)
            .context("USB interface unavailable")?;
        handle.set_alternate_setting(interface, 1)?;
        let mut link = Self {
            handle,
            model,
            version: 0,
        };
        let hello = match model {
            Model::Mic => 0xa0,
            Model::Mix => 0,
        };
        link.send(&[0, 0, 0, hello]).context("identify")?;
        let reply = link
            .request(&[0, 0, 0, hello + 1])
            .context("identify reply")?;
        ensure!(
            reply.len() >= 8 && reply[..4] == [0, 0, 0, hello + 2],
            "Invalid {model:?} identity"
        );
        link.version = u32::from_le_bytes(reply[4..8].try_into()?);
        ensure!(
            link.version >> 28 == 1,
            "Unsupported {model:?} firmware {}",
            link.firmware()
        );
        Ok(link)
    }
    pub fn location(&self) -> (u8, u8) {
        let d = self.handle.device();
        (d.bus_number(), d.address())
    }
    pub fn firmware(&self) -> String {
        let v = self.version;
        format!(
            "{}.{}.{}.{}",
            v >> 28,
            (v >> 24) & 15,
            (v >> 16) & 255,
            v & 65535
        )
    }
    pub fn send(&mut self, msg: &[u8]) -> Result<()> {
        let sent = match self.model {
            Model::Mic => self.handle.write_bulk(OUT, msg, IO_WAIT),
            Model::Mix => self.handle.write_interrupt(OUT, msg, IO_WAIT),
        }?;
        ensure!(sent == msg.len(), "Short USB transfer");
        Ok(())
    }
    pub fn read(&self, data: &mut [u8], timeout: Duration) -> rusb::Result<usize> {
        match self.model {
            Model::Mic => self.handle.read_bulk(IN, data, timeout),
            Model::Mix => self.handle.read_interrupt(IN, data, timeout),
        }
    }
    pub fn request(&mut self, msg: &[u8]) -> Result<Vec<u8>> {
        self.send(msg)?;
        let mut reply = [0u8; 512];
        let size = match self.model {
            Model::Mic => 512,
            Model::Mix => 64,
        };
        let n = self.read(&mut reply[..size], IO_WAIT).context("USB in")?;
        Ok(reply[..n].to_vec())
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.handle.set_alternate_setting(self.model.interface(), 0);
    }
}
