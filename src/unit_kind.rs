#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit { Nbt, Evo, EntryNav2, Mgu }

/// which head unit the last job saw, from its own lines (None before the first job)
pub fn unit_kind(log: &str) -> Option<Unit> {
    if log.contains("NBT EVO head unit") {
        Some(Unit::Evo)
    } else if log.contains("EntryNav2 head unit") {
        Some(Unit::EntryNav2)
    } else if log.contains("parts of an NBT EVO") {
        None // an NBT EVO the NBT check refused: not an NBT, whatever it printed before
    } else if log.contains("System: QNX") {
        Some(Unit::Nbt)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn unit_kind_from_the_log() {
        use super::{unit_kind, Unit};
        assert_eq!(unit_kind(""), None);
        assert_eq!(unit_kind("System: QNX 6.5.0\n  ok      HMI data directory"), Some(Unit::Nbt));
        assert_eq!(unit_kind("System: QNX 6.5.0\nERROR: This head unit has parts of an NBT EVO"), None);
        assert_eq!(unit_kind("NBT EVO head unit: Android Auto 1.9.134"), Some(Unit::Evo));
        assert_eq!(unit_kind("EntryNav2 head unit: Android Auto 1.0.0"), Some(Unit::EntryNav2));
    }

}
