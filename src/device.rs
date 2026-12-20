use crate::error::RakitError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceFormFactor {
    Mobile,
    Tablet,
    Tv,
    Watch,
    Emulator,
}

impl DeviceFormFactor {
    pub fn label(&self) -> &'static str {
        match self {
            DeviceFormFactor::Mobile => "Mobile",
            DeviceFormFactor::Tablet => "Tablet",
            DeviceFormFactor::Tv => "Android TV",
            DeviceFormFactor::Watch => "Wear OS",
            DeviceFormFactor::Emulator => "Emulator",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub serial: String,
    pub state: String,
    pub model: Option<String>,
}

impl Device {
    pub fn form_factor(&self) -> DeviceFormFactor {
        let s_lower = self.serial.to_ascii_lowercase();
        let m_lower = self
            .model
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();

        if s_lower.starts_with("emulator-")
            || m_lower.contains("sdk")
            || m_lower.contains("emulator")
            || m_lower.contains("vbox")
            || m_lower.contains("genymotion")
        {
            return DeviceFormFactor::Emulator;
        }
        if m_lower.contains("watch") || m_lower.contains("wear") {
            return DeviceFormFactor::Watch;
        }
        if m_lower.contains("bravia")
            || m_lower.contains("shield")
            || m_lower.contains("chromecast")
            || m_lower.contains("mibox")
            || m_lower.contains(" tv")
            || m_lower.starts_with("tv")
            || m_lower.contains("adt-")
        {
            return DeviceFormFactor::Tv;
        }
        if m_lower.contains("pad")
            || m_lower.contains("tab")
            || m_lower.contains("tablet")
            || m_lower.contains("sm-t")
            || m_lower.contains("sm-x")
        {
            return DeviceFormFactor::Tablet;
        }
        DeviceFormFactor::Mobile
    }
}

/// Mem-parsing keluaran `adb devices -l` menjadi daftar perangkat.
pub fn parse_devices_output(output: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    for raw in output.lines() {
        let line = raw.trim();
        if line.is_empty()
            || line.starts_with("List of devices")
            || line.starts_with('*')
        {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state) = parts.next() else {
            continue;
        };
        let mut model = None;
        for token in parts {
            if let Some(val) = token.strip_prefix("model:") {
                if !val.is_empty() {
                    model = Some(val.replace('_', " "));
                }
            }
        }
        devices.push(Device {
            serial: serial.to_string(),
            state: state.to_string(),
            model,
        });
    }
    devices
}

/// Memformat daftar perangkat untuk pesan error atau tampilan ringkas.
pub fn format_device_list(devices: &[Device]) -> String {
    devices
        .iter()
        .map(|d| {
            let model = d.model.as_deref().unwrap_or("-");
            format!("  - {:<24} {:<14} model: {}", d.serial, d.state, model)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Memilih satu perangkat sesuai aturan Rakit v0.1.
/// `example_cmd` adalah template contoh perintah setelah `--serial <SERIAL>`.
pub fn select_device<'a>(
    devices: &'a [Device],
    requested_serial: Option<&str>,
    example_cmd: &str,
) -> Result<&'a Device, RakitError> {
    if let Some(serial) = requested_serial {
        let dev = devices
            .iter()
            .find(|d| d.serial == serial)
            .ok_or_else(|| RakitError::DeviceNotFound {
                serial: serial.to_string(),
            })?;
        return ensure_ready(dev);
    }

    match devices.len() {
        0 => Err(RakitError::NoDevices),
        1 => ensure_ready(&devices[0]),
        count => {
            let first_ready = devices
                .iter()
                .find(|d| d.state == "device")
                .map(|d| d.serial.as_str())
                .unwrap_or(devices[0].serial.as_str());
            Err(RakitError::MultipleDevices {
                count,
                listing: format_device_list(devices),
                example: format!("rakit --serial {} {}", first_ready, example_cmd),
            })
        }
    }
}

fn ensure_ready(dev: &Device) -> Result<&Device, RakitError> {
    match dev.state.as_str() {
        "device" => Ok(dev),
        "unauthorized" => Err(RakitError::DeviceUnauthorized {
            serial: dev.serial.clone(),
        }),
        "offline" => Err(RakitError::DeviceOffline {
            serial: dev.serial.clone(),
        }),
        other => Err(RakitError::DeviceNotReady {
            serial: dev.serial.clone(),
            state: other.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
List of devices attached
emulator-5554          device product:sdk_gphone64_x86_64 model:sdk_gphone64_x86_64 device:emu64xa transport_id:1
R58M123456A            unauthorized usb:1-2 transport_id:2
";

    #[test]
    fn parse_devices_extracts_serial_state_and_model() {
        let devs = parse_devices_output(SAMPLE);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].serial, "emulator-5554");
        assert_eq!(devs[0].state, "device");
        assert_eq!(devs[0].model.as_deref(), Some("sdk gphone64 x86 64"));
        assert_eq!(devs[1].serial, "R58M123456A");
        assert_eq!(devs[1].state, "unauthorized");
        assert_eq!(devs[1].model, None);
    }

    #[test]
    fn select_device_rejects_multiple_without_serial() {
        let devs = parse_devices_output(SAMPLE);
        let err = select_device(&devs, None, "install app-debug.apk").unwrap_err();
        assert!(matches!(err, RakitError::MultipleDevices { count: 2, .. }));
    }

    #[test]
    fn select_device_uses_explicit_serial() {
        let devs = parse_devices_output(SAMPLE);
        let dev = select_device(&devs, Some("emulator-5554"), "install app-debug.apk").unwrap();
        assert_eq!(dev.serial, "emulator-5554");
    }

    #[test]
    fn select_device_reports_unauthorized_and_offline() {
        let devs = parse_devices_output(SAMPLE);
        let err = select_device(&devs, Some("R58M123456A"), "logs com.example").unwrap_err();
        assert!(matches!(err, RakitError::DeviceUnauthorized { .. }));

        let offline = parse_devices_output("List of devices attached\nABC123 offline\n");
        let err = select_device(&offline, None, "logs com.example").unwrap_err();
        assert!(matches!(err, RakitError::DeviceOffline { .. }));
    }

    #[test]
    fn select_device_reports_no_devices() {
        let empty = parse_devices_output("List of devices attached\n\n");
        let err = select_device(&empty, None, "devices").unwrap_err();
        assert!(matches!(err, RakitError::NoDevices));
    }

    #[test]
    fn detects_device_form_factors() {
        let emu = Device {
            serial: "emulator-5554".into(),
            state: "device".into(),
            model: Some("sdk gphone64 x86 64".into()),
        };
        assert_eq!(emu.form_factor(), super::DeviceFormFactor::Emulator);

        let tab = Device {
            serial: "ABC123".into(),
            state: "device".into(),
            model: Some("Xiaomi Pad 6".into()),
        };
        assert_eq!(tab.form_factor(), super::DeviceFormFactor::Tablet);

        let tv = Device {
            serial: "192.168.1.20:5555".into(),
            state: "device".into(),
            model: Some("BRAVIA 4K".into()),
        };
        assert_eq!(tv.form_factor(), super::DeviceFormFactor::Tv);

        let watch = Device {
            serial: "W123".into(),
            state: "device".into(),
            model: Some("Pixel Watch 2".into()),
        };
        assert_eq!(watch.form_factor(), super::DeviceFormFactor::Watch);

        let phone = Device {
            serial: "192.168.18.6:35865".into(),
            state: "device".into(),
            model: Some("2404APC5FG".into()),
        };
        assert_eq!(phone.form_factor(), super::DeviceFormFactor::Mobile);
    }
}
