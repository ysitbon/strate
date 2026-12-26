//! Stable logical identities, independent of storage order and of any renderer.

use std::fmt;

const fn fnv1a(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    hash
}

/// Hashes a stable key. The same key yields the same value on every platform.
#[must_use]
pub const fn stable_hash(key: &str) -> u64 {
    fnv1a(0xcbf2_9ce4_8422_2325, key.as_bytes())
}

macro_rules! stable_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(u64);

        impl $name {
            #[must_use]
            pub const fn from_name(name: &str) -> Self {
                Self(stable_hash(name))
            }

            #[must_use]
            pub const fn value(self) -> u64 {
                self.0
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!(stringify!($name), "({:016x})"), self.0)
            }
        }
    };
}

stable_id!(
    /// A walkable floor or slope.
    SurfaceId
);
stable_id!(
    /// A shared edge through which a body changes surface.
    PortalId
);
stable_id!(
    /// A group of portals that open and close together.
    PassageId
);
stable_id!(
    /// A solid piece of a building.
    PartId
);
stable_id!(
    /// A volume that people occupy.
    SpaceId
);
stable_id!(
    /// The building or site that originally owned a part.
    GroupId
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_depend_only_on_their_name() {
        assert_eq!(PartId::from_name("wall"), PartId::from_name("wall"));
        assert_ne!(PartId::from_name("wall"), PartId::from_name("wall/2"));
        // Pinned value: changing the hash would silently rename every saved identity.
        assert_eq!(stable_hash("a"), 0xaf63_dc4c_8601_ec8c);
    }
}
