// SPDX-License-Identifier: GPL-3.0-or-later
//! The game's achievements: titles and descriptions written for the engine (its
//! `achievements/catalog.rs`, GPL-3.0-or-later), not the game's own. This list is that one, and a test
//! keeps them the same.

use serde::Serialize;

/// How many the game has, numbered from 1.
pub const BASE: u32 = 54;
/// The one the engine adds when all of them are unlocked.
pub const ALL_DONE: u32 = 1000;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Bronze,
    Silver,
    Gold,
    Mythic,
}
use Tier::{Bronze, Gold, Mythic, Silver};

impl Tier {
    pub fn of(name: &str) -> Option<Tier> {
        match name.trim().to_ascii_lowercase().as_str() {
            "bronze" => Some(Bronze),
            "silver" => Some(Silver),
            "gold" => Some(Gold),
            "mythic" | "platinum" => Some(Mythic),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub gamerscore: u32,
    pub tier: Tier,
    /// What the count goes to (1: done or not).
    pub max: u32,
    /// Of the story: hidden until it is unlocked.
    pub hidden: bool,
}

pub struct Fixed(u32, &'static str, &'static str, u32, Tier, u32, bool);

const fn entry(id: u32, title: &'static str, description: &'static str, gamerscore: u32, tier: Tier, max: u32, hidden: bool) -> Fixed {
    Fixed(id, title, description, gamerscore, tier, max, hidden)
}

impl From<&Fixed> for Entry {
    fn from(f: &Fixed) -> Entry {
        Entry { id: f.0, title: f.1.into(), description: f.2.into(), gamerscore: f.3, tier: f.4, max: f.5, hidden: f.6 }
    }
}

pub const LIST: [Fixed; 55] = [
    entry(1, "Keys Arrival", "Complete the opening story sequence in Leonida.", 10, Bronze, 1, true),
    entry(2, "Fresh Out of Parole", "Reunite and establish a foothold on the coast.", 10, Bronze, 1, true),
    entry(3, "First Score", "Pull off your first major job together.", 10, Bronze, 1, true),
    entry(4, "Vice Lights", "Reach the Vice City chapter of the story.", 10, Bronze, 1, true),
    entry(5, "Low Tide, High Stakes", "Finish the Grassrivers story arc.", 15, Bronze, 1, true),
    entry(6, "Port Authority", "Complete the Port Gellhorn story chapter.", 15, Bronze, 1, true),
    entry(7, "Into the Hills", "Complete the Mount Kalaga story chapter.", 15, Bronze, 1, true),
    entry(8, "Neon Fallout", "Survive the mid-story turning point.", 15, Bronze, 1, true),
    entry(9, "All Bets In", "Complete the penultimate heist setup.", 15, Bronze, 1, true),
    entry(10, "Heat Wave", "Escape the state-wide crackdown.", 15, Bronze, 1, true),
    entry(11, "Point of No Return", "Lock in your plan for the final job.", 15, Bronze, 1, true),
    entry(12, "Sunset Over Vice", "Complete the main story finale.", 100, Gold, 1, true),
    entry(13, "State Champion", "Reach 100% total game completion across Leonida.", 100, Gold, 100, false),
    entry(14, "Daredevil Circuit", "Complete all 250 stunt challenges across the state.", 40, Silver, 250, false),
    entry(15, "Jack of All Trades", "Try all 9 distinct recreation and side activity types.", 15, Bronze, 9, false),
    entry(16, "Deadeye Discipline", "Clear all 42 shooting range drills.", 15, Bronze, 42, false),
    entry(17, "Airspace Ace", "Win all 14 drone race courses.", 15, Bronze, 14, false),
    entry(18, "Street Legend", "Finish first in 20 sanctioned street and off-road races.", 15, Bronze, 20, false),
    entry(19, "Clean Getaway", "Lose a maximum-level police pursuit.", 10, Bronze, 1, false),
    entry(20, "Two-Lane Drift", "Hold a clean continuous drift at high speed.", 10, Bronze, 1, false),
    entry(21, "Full Throttle", "Reach top speed in a tuned performance car.", 10, Bronze, 1, false),
    entry(22, "Coastal Flyer", "Pilot an aircraft cleanly under key bridges.", 10, Bronze, 1, false),
    entry(23, "Deep Water", "Explore the reefs and wrecks off the Leonida Keys.", 10, Bronze, 1, false),
    entry(24, "Local Legends", "Complete all 8 stranger storylines across Leonida.", 40, Silver, 8, false),
    entry(25, "Good Samaritan", "Step in to resolve a roadside world encounter.", 10, Bronze, 1, false),
    entry(26, "Night Owl", "Visit a club and take in a full late-night set.", 10, Bronze, 1, false),
    entry(27, "Inner Calm", "Discover and complete all 18 meditation spots.", 15, Bronze, 18, false),
    entry(28, "Picture Perfect", "Capture and save a scenic shot with Photo Studio.", 10, Bronze, 1, false),
    entry(29, "Full Deck", "Assemble all 3 collectible card sets.", 15, Bronze, 3, false),
    entry(30, "Checked In Everywhere", "Log in at all 100 social check-in landmarks.", 40, Silver, 100, false),
    entry(31, "Challenge Accepted", "Complete 50 gameplay and mastery challenges.", 40, Silver, 50, false),
    entry(32, "Custom Ride", "Fully upgrade a personal vehicle at a mod shop.", 10, Bronze, 1, false),
    entry(33, "Fresh Fit", "Assemble a custom outfit across every apparel slot.", 10, Bronze, 1, false),
    entry(34, "Motorhead", "Drive 100 unique vehicle models across Leonida.", 15, Bronze, 100, false),
    entry(35, "Open Water", "Cross the channel on a personal watercraft.", 10, Bronze, 1, false),
    entry(36, "Swamp Runner", "Navigate the wetlands at speed in an airboat.", 10, Bronze, 1, false),
    entry(37, "Backcountry Tracker", "Observe rare wildlife in the northern wilds.", 10, Bronze, 1, false),
    entry(38, "Silent Approach", "Clear an enemy compound without tripping an alarm.", 10, Bronze, 1, false),
    entry(39, "Vault Cracker", "Crack all 5 regional bank vaults.", 15, Bronze, 5, false),
    entry(40, "High Roller", "Win a big payout at a local wagering venue.", 10, Bronze, 1, false),
    entry(41, "Cartographer", "Reveal all 52 map regions across Leonida.", 40, Silver, 52, false),
    entry(42, "Turf Cleared", "Shut down all 9 rival gang operations.", 40, Silver, 9, false),
    entry(43, "Partner Sync", "Execute a seamless dual-character takedown.", 10, Bronze, 1, false),
    entry(44, "Bounty Hunter", "Bring in a high-value bail target alive.", 10, Bronze, 1, false),
    entry(45, "Off the Grid", "Evade search helicopters from the wilderness.", 10, Bronze, 1, true),
    entry(46, "Urban Legend", "Uncover a hidden Leonida urban myth encounter.", 10, Bronze, 1, true),
    entry(47, "Crossroads", "Reach 500 cumulative world reputation choices.", 20, Bronze, 500, false),
    entry(48, "Air Support", "Land a helicopter on a downtown skyscraper pad.", 10, Bronze, 1, false),
    entry(49, "Precision Driver", "Finish a timed point-to-point run with zero collisions.", 10, Bronze, 1, false),
    entry(50, "Arsenal Ready", "Customize a full loadout with optics and grips.", 10, Bronze, 1, false),
    entry(51, "Dirty Money", "Collect 250,000 in marked bills.", 15, Bronze, 250_000, false),
    entry(52, "Big Spender", "Spend 100,000 across shops and services.", 15, Bronze, 100_000, false),
    entry(53, "Real Estate Mogul", "Acquire all 8 purchasable garages.", 15, Bronze, 8, false),
    entry(54, "Scooter Duo", "Cruise 10 miles alongside your partner on scooters.", 10, Bronze, 10, false),
    entry(ALL_DONE, "King of Leonida", "Unlock all 54 base achievements.", 0, Mythic, BASE, false),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_be_the_engines_list() {
        let engine = include_str!("../../../../../engine/crates/suspect-hle/src/achievements/catalog.rs");
        let theirs: Vec<String> = engine
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("entry("))
            .map(|l| l.replace("AchievementTier::", "").replace("PLATINUM_ID", "1000").replace("BASE_COUNT", "54").replace("250_000", "250000").replace("100_000", "100000"))
            .collect();
        let ours: Vec<String> = LIST.iter().map(|f| format!("entry({}, {:?}, {:?}, {}, {:?}, {}, {}),", f.0, f.1, f.2, f.3, f.4, f.5, f.6)).collect();
        assert_eq!(ours, theirs);
        assert_eq!(LIST.iter().map(|f| f.3).sum::<u32>(), 1000);
        assert_eq!(LIST.iter().map(|f| f.0).collect::<Vec<_>>(), (1..=BASE).chain([ALL_DONE]).collect::<Vec<_>>());
    }
}
