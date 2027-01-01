//! `media`: which removable disks are attached, from `diskutil list -plist external physical` (read on stdin, so the engine
//! runs no tool and changes nothing). The Mac app lists them; it never erases, formats or writes to one.
use serde_json::{json, Map, Value};

struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    /// the next tag, with the text in front of it
    fn tag(&mut self) -> Option<(&'a str, &'a str)> {
        let start = self.rest.find('<')?;
        let end = start + self.rest[start..].find('>')?;
        let (text, tag) = (&self.rest[..start], &self.rest[start + 1..end]);
        self.rest = &self.rest[end + 1..];
        Some((text, tag))
    }

    fn value(&mut self, tag: &str) -> Option<Value> {
        Some(match tag {
            "dict" => {
                let mut map = Map::new();
                loop {
                    let (_, t) = self.tag()?;
                    match t {
                        "/dict" => break Value::Object(map),
                        "key" => {
                            let (name, close) = self.tag()?;
                            if close != "/key" {
                                return None;
                            }
                            let (_, t) = self.tag()?;
                            map.insert(unescape(name), self.value(t)?);
                        }
                        _ => return None,
                    }
                }
            }
            "array" => {
                let mut items = Vec::new();
                loop {
                    let (_, t) = self.tag()?;
                    if t == "/array" {
                        break Value::Array(items);
                    }
                    items.push(self.value(t)?);
                }
            }
            "array/" => Value::Array(Vec::new()),
            "dict/" => Value::Object(Map::new()),
            "true/" => Value::Bool(true),
            "false/" => Value::Bool(false),
            "string" | "integer" | "real" | "date" | "data" => {
                let (text, close) = self.tag()?;
                if close != format!("/{tag}") {
                    return None;
                }
                match tag {
                    "integer" => text.trim().parse::<u64>().map(Value::from).ok()?,
                    _ => Value::String(unescape(text)),
                }
            }
            "string/" => Value::String(String::new()),
            _ => return None,
        })
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

pub(crate) fn parse(xml: &str) -> Option<Value> {
    let mut r = Reader { rest: xml };
    loop {
        let (_, t) = r.tag()?;
        if t == "dict" {
            return r.value(t);
        }
    }
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

/// Every external physical disk with its volumes. `warning` says what the disk holds, for a person about to pick one: the app
/// only shows it. An empty list is a normal answer; input that is not a disk list is an error.
pub(crate) fn list(xml: &str) -> Result<Value, String> {
    let plist = parse(xml).ok_or("not a diskutil property list")?;
    let entries = plist["AllDisksAndPartitions"].as_array().ok_or("not a diskutil disk list")?;
    let disks: Vec<Value> = entries
        .iter()
        .map(|d| {
            let volumes: Vec<Value> = d["Partitions"]
                .as_array()
                .map(|p| p.as_slice())
                .unwrap_or(&[])
                .iter()
                .map(|p| {
                    json!({
                        "id": text(p, "DeviceIdentifier"),
                        "name": text(p, "VolumeName"),
                        "filesystem": text(p, "Content"),
                        "mount": text(p, "MountPoint"),
                        "bytes": p["Size"].as_u64().unwrap_or(0),
                    })
                })
                .collect();
            let held: Vec<String> = volumes.iter().filter_map(|v| v["mount"].as_str().filter(|m| !m.is_empty()).map(String::from)).collect();
            let warning = if held.is_empty() { "No mounted volumes".to_string() } else { format!("Holds {}", held.join(", ")) };
            json!({"id": text(d, "DeviceIdentifier"), "bytes": d["Size"].as_u64().unwrap_or(0), "volumes": volumes, "warning": warning})
        })
        .collect();
    Ok(json!({"disks": disks}))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STICK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>AllDisksAndPartitions</key><array>
<dict><key>DeviceIdentifier</key><string>disk4</string><key>Size</key><integer>15931539456</integer>
<key>Partitions</key><array>
<dict><key>DeviceIdentifier</key><string>disk4s1</string><key>Content</key><string>DOS_FAT_32</string>
<key>VolumeName</key><string>R&amp;D STICK</string><key>MountPoint</key><string>/Volumes/R&amp;D STICK</string><key>Size</key><integer>15931000000</integer></dict>
</array></dict>
<dict><key>DeviceIdentifier</key><string>disk5</string><key>Size</key><integer>8000000000</integer></dict>
</array><key>WholeDisks</key><array><string>disk4</string><string>disk5</string></array></dict></plist>"#;

    #[test]
    fn disks_volumes_and_entities() {
        let v = list(STICK).unwrap();
        let disks = v["disks"].as_array().unwrap();
        assert_eq!(disks.len(), 2);
        assert_eq!(disks[0]["id"], "disk4");
        assert_eq!(disks[0]["bytes"], 15931539456u64);
        assert_eq!(disks[0]["volumes"][0]["name"], "R&D STICK");
        assert_eq!(disks[0]["warning"], "Holds /Volumes/R&D STICK");
        assert_eq!(disks[1]["warning"], "No mounted volumes");
        assert_eq!(disks[1]["volumes"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn no_external_disks_is_an_empty_list() {
        let xml = r#"<plist version="1.0"><dict><key>AllDisksAndPartitions</key><array></array></dict></plist>"#;
        assert_eq!(list(xml).unwrap(), json!({"disks": []}));
    }

    #[test]
    fn real_diskutil_output_with_no_external_disks() {
        let xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n\t<key>AllDisks</key>\n\t<array/>\n\t<key>AllDisksAndPartitions</key>\n\t<array/>\n\t<key>WholeDisks</key>\n\t<array/>\n</dict>\n</plist>\n";
        assert_eq!(list(xml).unwrap(), json!({"disks": []}));
    }

    #[test]
    fn anything_else_is_an_error() {
        assert!(list("").is_err());
        assert!(list("not xml").is_err());
        assert!(list("<plist><dict><key>Other</key><string>x</string></dict></plist>").is_err());
        assert!(list("<plist><dict><key>AllDisksAndPartitions</key><array><dict><key>X</key></dict></array></dict></plist>").is_err());
    }
}
