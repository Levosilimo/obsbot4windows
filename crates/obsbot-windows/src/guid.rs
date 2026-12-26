use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct XuGuid(pub u128);

impl XuGuid {
    pub const fn from_u128(value: u128) -> Self {
        Self(value)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let trimmed = text.trim().trim_matches(|c| c == '{' || c == '}');
        let groups: Vec<&str> = trimmed.split('-').collect();
        if groups.len() != 5
            || groups.iter().map(|group| group.len()).collect::<Vec<_>>() != [8, 4, 4, 4, 12]
            || groups
                .iter()
                .any(|group| !group.chars().all(|c| c.is_ascii_hexdigit()))
        {
            return Err(format!("{text:?} is not a canonical GUID"));
        }
        let joined: String = groups.concat();
        u128::from_str_radix(&joined, 16)
            .map(Self)
            .map_err(|error| format!("{text:?} is not a GUID: {error}"))
    }
}

impl fmt::Display for XuGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hex = format!("{:032x}", self.0);
        write!(
            f,
            "{}-{}-{}-{}-{}",
            &hex[0..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
        )
    }
}

impl std::str::FromStr for XuGuid {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}
