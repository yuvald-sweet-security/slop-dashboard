//! What the city can wear: rewards of several kinds, one of each at a time.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Hat,
    Scarf,
    Crane,
    Ball,
    Car,
    Tower,
    Lot,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Hat,
        Kind::Scarf,
        Kind::Crane,
        Kind::Ball,
        Kind::Car,
        Kind::Tower,
        Kind::Lot,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Hat => "Hats",
            Kind::Scarf => "Scarves",
            Kind::Crane => "Cranes",
            Kind::Ball => "Wrecking balls",
            Kind::Car => "Cars",
            Kind::Tower => "Tower",
            Kind::Lot => "Empty lots",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reward {
    TopHat,
    Nightcap,
    Viking,
    Wizard,
    Crown,
    Wool,
    BowTie,
    Medal,
    Giraffe,
    Flamingo,
    CandyCane,
    Disco,
    Snowball,
    Taxi,
    Limousine,
    Saucer,
    GolfFlag,
    Dragon,
    Trees,
    Flowers,
}

impl Reward {
    pub const ALL: [Reward; 20] = [
        Reward::TopHat,
        Reward::Nightcap,
        Reward::Viking,
        Reward::Wizard,
        Reward::Crown,
        Reward::Wool,
        Reward::BowTie,
        Reward::Medal,
        Reward::Giraffe,
        Reward::Flamingo,
        Reward::CandyCane,
        Reward::Disco,
        Reward::Snowball,
        Reward::Taxi,
        Reward::Limousine,
        Reward::Saucer,
        Reward::GolfFlag,
        Reward::Dragon,
        Reward::Trees,
        Reward::Flowers,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Reward::TopHat => "Top hat",
            Reward::Nightcap => "Nightcap",
            Reward::Viking => "Viking helmet",
            Reward::Wizard => "Wizard hat",
            Reward::Crown => "Crown",
            Reward::Wool => "Wool scarf",
            Reward::BowTie => "Bow tie",
            Reward::Medal => "Medal",
            Reward::Giraffe => "Giraffes",
            Reward::Flamingo => "Flamingos",
            Reward::CandyCane => "Candy canes",
            Reward::Disco => "Disco ball",
            Reward::Snowball => "Snowball",
            Reward::Taxi => "Taxis",
            Reward::Limousine => "Limousines",
            Reward::Saucer => "Flying saucers",
            Reward::GolfFlag => "Golf flag",
            Reward::Dragon => "Dragon",
            Reward::Trees => "Trees",
            Reward::Flowers => "Flower beds",
        }
    }

    pub fn kind(self) -> Kind {
        use Reward::*;
        match self {
            TopHat | Nightcap | Viking | Wizard | Crown => Kind::Hat,
            Wool | BowTie | Medal => Kind::Scarf,
            Giraffe | Flamingo | CandyCane => Kind::Crane,
            Disco | Snowball => Kind::Ball,
            Taxi | Limousine | Saucer => Kind::Car,
            GolfFlag | Dragon => Kind::Tower,
            Trees | Flowers => Kind::Lot,
        }
    }
}

/// At most one reward of each kind.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Vec<serde_json::Value>")]
pub struct Outfit(Vec<Reward>);

impl Outfit {
    pub fn worn(&self, kind: Kind) -> Option<Reward> {
        self.0.iter().copied().find(|r| r.kind() == kind)
    }

    /// Replaces what is worn of the same kind.
    pub fn wear(&mut self, reward: Reward) {
        self.take_off(reward.kind());
        self.0.push(reward);
    }

    pub fn take_off(&mut self, kind: Kind) {
        self.0.retain(|r| r.kind() != kind);
    }
}

/// Leaves out rewards that this version doesn't know.
impl From<Vec<serde_json::Value>> for Outfit {
    fn from(saved: Vec<serde_json::Value>) -> Self {
        let mut out = Outfit::default();
        for reward in saved {
            if let Ok(reward) = serde_json::from_value(reward) {
                out.wear(reward);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_of_each_kind() {
        let mut outfit = Outfit::default();
        for reward in [Reward::Crown, Reward::Taxi, Reward::Wizard] {
            outfit.wear(reward);
        }
        assert_eq!(outfit.worn(Kind::Hat), Some(Reward::Wizard));
        assert_eq!(outfit.worn(Kind::Car), Some(Reward::Taxi));
        outfit.take_off(Kind::Hat);
        assert_eq!(outfit.worn(Kind::Hat), None);
        assert_eq!(outfit.worn(Kind::Car), Some(Reward::Taxi));
    }

    #[test]
    fn saved_outfits_can_have_unknown_rewards() {
        let outfit: Outfit = serde_json::from_str(r#"["jetpack","bow-tie",7]"#).unwrap();
        assert_eq!(outfit.worn(Kind::Scarf), Some(Reward::BowTie));
        assert_eq!(serde_json::to_string(&outfit).unwrap(), r#"["bow-tie"]"#);
    }
}
