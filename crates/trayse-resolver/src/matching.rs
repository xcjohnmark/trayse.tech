//! Fixture matching across the two providers (phase 3.4.1, §12.10 of the
//! template: `secondary_fixture_id` is "matched by the protocol API from
//! teams and scheduled kick-off").
//!
//! **[Proposed]** heuristic. A secondary fixture matches when it is in the
//! mapped competition, its scheduled kick-off is within
//! [`KICKOFF_TOLERANCE_SECS`] of the primary's, and both the home team and
//! the away team match by name ([`same_team`]). Exactly one candidate must
//! match; none or several is refused, and the market is not admitted.

use crate::report::MatchReport;

/// Kick-off times may differ by a few minutes between providers.
pub const KICKOFF_TOLERANCE_SECS: i64 = 15 * 60;

/// A competition both providers cover: football-data.org code, API-Football
/// league id, and name. Verified 8 Dec 2026 against both APIs for the
/// leagues (current season 2026 on API-Football); CL from today's fixtures.
/// EC and WC are listed by both but have no current season.
pub const COMPETITIONS: &[(&str, u32, &str)] = &[
    ("PL", 39, "Premier League"),
    ("ELC", 40, "Championship"),
    ("PD", 140, "La Liga"),
    ("SA", 135, "Serie A"),
    ("BL1", 78, "Bundesliga"),
    ("FL1", 61, "Ligue 1"),
    ("DED", 88, "Eredivisie"),
    ("PPL", 94, "Primeira Liga"),
    ("BSA", 71, "Campeonato Brasileiro Série A"),
    ("CL", 2, "UEFA Champions League"),
];

/// API-Football league id for a football-data.org competition code.
pub fn secondary_league(code: &str) -> Option<u32> {
    COMPETITIONS.iter().find(|c| c.0 == code).map(|c| c.1)
}

/// Club-form words that carry no identity.
const STOP: &[&str] = &[
    "fc", "cf", "afc", "sc", "ssc", "ac", "as", "rb", "sk", "fk", "fa", "pae", "club", "de", "cd",
    "ud", "sv", "vfl", "tsg", "bv", "kv", "ss", "us", "rc", "sad", "calcio", "futbol", "football",
    "clube", "the", "and", "ca", "cr", "ec", "se",
];

/// Common short forms.
const ALIAS: &[(&str, &str)] = &[("utd", "united"), ("man", "manchester")];

/// Lower-case ASCII tokens with accents folded and club-form words removed.
pub fn tokens(name: &str) -> Vec<String> {
    let folded: String = name
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ı' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ş' | 'ś' | 'š' => 's',
            'ğ' => 'g',
            'ž' | 'ż' | 'ź' => 'z',
            'ł' => 'l',
            'ř' => 'r',
            'č' | 'ć' => 'c',
            c => c,
        })
        .collect();
    folded
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty() && !STOP.contains(t))
        .map(|t| {
            ALIAS
                .iter()
                .find(|a| a.0 == t)
                .map_or_else(|| t.to_string(), |a| a.1.to_string())
        })
        .collect()
}

fn common_prefix(a: &str, b: &str) -> usize {
    a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count()
}

/// Two names refer to the same team: every significant token (longer than
/// two letters) of the name with fewer of them equals, or shares a prefix of
/// at least 4 letters with, a token of the other ("west brom" / "west
/// bromwich albion", "wolves" / "wolverhampton wanderers"); or one name's
/// only token is the initials of the other ("qpr" / "queens park rangers").
pub fn same_team(a: &str, b: &str) -> bool {
    let (ta, tb) = (tokens(a), tokens(b));
    if ta.is_empty() || tb.is_empty() {
        return false;
    }
    let significant = |t: &[String]| {
        t.iter()
            .filter(|x| x.len() > 2)
            .cloned()
            .collect::<Vec<_>>()
    };
    let (sa, sb) = (significant(&ta), significant(&tb));
    let (short, long) = if sa.len() <= sb.len() {
        (&sa, &sb)
    } else {
        (&sb, &sa)
    };
    let pair = !short.is_empty()
        && short
            .iter()
            .all(|x| long.iter().any(|y| x == y || common_prefix(x, y) >= 4));
    let initials = |one: &[String], many: &[String]| {
        one.len() == 1
            && many.len() >= 2
            && one[0].len() == many.len()
            && many.iter().map(|t| t.as_bytes()[0]).eq(one[0].bytes())
    };
    pair || initials(&ta, &tb) || initials(&tb, &ta)
}

/// The result of looking for the primary fixture at the secondary source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    Found(String),
    NotFound,
    Ambiguous(Vec<String>),
}

/// Finds the one candidate that is the same match as `primary`, comparing
/// against the registered scheduled kick-off.
pub fn find_secondary(
    primary: &MatchReport,
    scheduled_kickoff: i64,
    candidates: &[MatchReport],
) -> Match {
    let hits: Vec<String> = candidates
        .iter()
        .filter(|c| {
            c.provider_kickoff
                .is_some_and(|k| (k - scheduled_kickoff).abs() <= KICKOFF_TOLERANCE_SECS)
                && same_team(&primary.home_team, &c.home_team)
                && same_team(&primary.away_team, &c.away_team)
        })
        .map(|c| c.fixture_id.clone())
        .collect();
    match hits.len() {
        0 => Match::NotFound,
        1 => Match::Found(hits[0].clone()),
        _ => Match::Ambiguous(hits),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pairing on 8 Dec 2026 (football-data.org name, API-Football
    /// name), read from both APIs.
    const TODAY: &[(&str, &str)] = &[
        ("Villarreal CF", "Villarreal"),
        ("Sabah FK", "Sabah FA"),
        ("Viking FK", "Viking"),
        ("Feyenoord Rotterdam", "Feyenoord"),
        ("Queens Park Rangers FC", "QPR"),
        ("Wolverhampton Wanderers FC", "Wolves"),
        ("West Bromwich Albion FC", "West Brom"),
        ("Cardiff City FC", "Cardiff"),
        ("Millwall FC", "Millwall"),
        ("Sheffield United FC", "Sheffield Utd"),
        ("Swansea City AFC", "Swansea"),
        ("Bolton Wanderers FC", "Bolton"),
        ("Blackburn Rovers FC", "Blackburn"),
        ("Norwich City FC", "Norwich"),
        ("Wrexham AFC", "Wrexham"),
        ("Charlton Athletic FC", "Charlton"),
        ("West Ham United FC", "West Ham"),
        ("Middlesbrough FC", "Middlesbrough"),
        ("Birmingham City FC", "Birmingham"),
        ("Watford FC", "Watford"),
        ("AS Roma", "AS Roma"),
        ("Sporting Clube de Portugal", "Sporting CP"),
        ("FC Barcelona", "Barcelona"),
        ("Manchester City FC", "Manchester City"),
        ("PAE AEK", "AEK Athens FC"),
        ("Galatasaray SK", "Galatasaray"),
        ("FC Bayern München", "Bayern München"),
        ("SK Slavia Praha", "Slavia Praha"),
        ("SSC Napoli", "Napoli"),
        ("Club Brugge KV", "Club Brugge KV"),
        ("Manchester United FC", "Manchester United"),
        ("RB Leipzig", "RB Leipzig"),
        ("Aston Villa FC", "Aston Villa"),
        ("Paris Saint-Germain FC", "Paris Saint Germain"),
        ("Real Sociedad de Fútbol", "Real Sociedad"),
    ];

    #[test]
    fn todays_pairs_match() {
        for (a, b) in TODAY {
            assert!(same_team(a, b), "{a} / {b}");
        }
    }

    #[test]
    fn different_teams_do_not_match() {
        for (a, b) in [
            ("Manchester City FC", "Manchester United"),
            ("West Ham United FC", "West Brom"),
            ("Sheffield United FC", "Sheffield Wednesday"),
            ("AS Roma", "Lazio"),
            ("Real Madrid CF", "Real Sociedad"),
            ("FC", "Watford"),
        ] {
            assert!(!same_team(a, b), "{a} / {b}");
        }
    }

    fn report(id: &str, home: &str, away: &str, kickoff: i64) -> MatchReport {
        MatchReport {
            provider: "API-Football".into(),
            fixture_id: id.into(),
            request: String::new(),
            read_at: 0,
            response_sha256: String::new(),
            status: crate::report::MatchStatus::NotStarted,
            provider_status: "NS".into(),
            provider_kickoff: Some(kickoff),
            actual_kickoff: None,
            home_team: home.into(),
            away_team: away.into(),
            competition: String::new(),
            regulation: None,
        }
    }

    #[test]
    fn finds_exactly_one_candidate() {
        let k = 1_796_759_100; // 19:45 UTC
        let cands = [
            report("1563314", "QPR", "Wolves", k),
            report("1563313", "Millwall", "Sheffield Utd", k),
            report("1563312", "Blackburn", "Norwich", k),
        ];
        let p = report(
            "561995",
            "Queens Park Rangers FC",
            "Wolverhampton Wanderers FC",
            k,
        );
        assert_eq!(
            find_secondary(&p, k, &cands),
            Match::Found("1563314".into())
        );
        // A different kick-off is not the same match.
        assert_eq!(find_secondary(&p, k + 3_600, &cands), Match::NotFound);
        // Home and away the other way round is not accepted.
        let swapped = report(
            "561995",
            "Wolverhampton Wanderers FC",
            "Queens Park Rangers FC",
            k,
        );
        assert_eq!(find_secondary(&swapped, k, &cands), Match::NotFound);
        let dup = [cands[0].clone(), report("9", "QPR", "Wolves", k + 60)];
        assert!(matches!(find_secondary(&p, k, &dup), Match::Ambiguous(_)));
    }
}
