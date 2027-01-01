//! Which tablet this is, and what is different there.

/// What the system says of the machine.
const MACHINE: &str = "/sys/devices/soc0/machine";

/// Pixels per inch of the Paper Pro Move: the interface is laid out for it.
const OF_THE_MOVE: f64 = 267.0;

/// As unknown ones are taken for a Move, those of the others count.
const OTHERS: [Device; 4] = [
    // The Paper Pro and the Paper Pure go by these names.
    Device::of("Ferrari", 229.0, true),
    Device::of("Tatsu", 226.0, true),
    Device::of("reMarkable 1", 226.0, false),
    Device::of("reMarkable 2", 226.0, false),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Device {
    name: &'static str,
    /// Pixels per inch.
    dpi: f64,
    /// Whether it encrypts what it keeps, as its maker says.
    pub encrypts: bool,
}

impl Device {
    const fn of(name: &'static str, dpi: f64, encrypts: bool) -> Self {
        Self {
            name,
            dpi,
            encrypts,
        }
    }

    pub fn here() -> Self {
        let machine = std::fs::read_to_string(MACHINE);
        Self::named(&machine.unwrap_or_default())
    }

    /// The one whose system calls it `machine`.
    pub fn named(machine: &str) -> Self {
        let is_it = |one: &Self| machine.contains(one.name);
        let other = OTHERS.into_iter().find(is_it);
        other.unwrap_or(Self::of("Chiappa", OF_THE_MOVE, true))
    }

    /// How much smaller the interface is drawn than it is laid out, to be as large in the hand.
    pub fn scale(self) -> f64 {
        self.dpi / OF_THE_MOVE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tablet_is_known_by_what_its_system_says() {
        for (machine, pixels, encrypts) in [
            ("reMarkable Chiappa\n", 100.0, true),
            ("", 100.0, true),
            ("reMarkable Ferrari\n", 86.0, true),
            ("reMarkable Tatsu", 85.0, true),
            ("reMarkable 2.0", 85.0, false),
            ("reMarkable 1.0", 85.0, false),
        ] {
            let device = Device::named(machine);
            assert_eq!((100.0 * device.scale()).round(), pixels, "{machine}");
            assert_eq!(device.encrypts, encrypts, "{machine}");
        }
    }
}
