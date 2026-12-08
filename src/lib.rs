#![forbid(unsafe_code)]
//! SigmaOS-amavisd: Amavisd-new email scanner model.
//!
//! Real implementation: policies, scans, validation.
//! Replaces the 31-line stub.

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub id: String,
    pub name: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    pub id: String,
    pub policy_id: String,
    pub result: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmavisdError {
    EmptyPolicyName,
    DuplicatePolicy(String),
    /// Underlying I/O failure (message form to keep the error Eq).
    Io(String),
    /// Malformed store line (1-based).
    CorruptLine(usize),
}

impl fmt::Display for AmavisdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPolicyName => write!(f, "policy name must not be empty"),
            Self::DuplicatePolicy(id) => write!(f, "duplicate policy {:?}", id),
            Self::Io(e) => write!(f, "io error: {e}"),
            Self::CorruptLine(n) => write!(f, "corrupt store line {n}"),
        }
    }
}

impl std::error::Error for AmavisdError {}

pub struct Amavisd {
    pub name: String,
    policies: BTreeMap<String, Policy>,
    scans: BTreeMap<String, Scan>,
}

impl Amavisd {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            policies: BTreeMap::new(),
            scans: BTreeMap::new(),
        }
    }

    pub fn add_policy(&mut self, p: Policy) -> Result<(), AmavisdError> {
        if p.name.trim().is_empty() {
            return Err(AmavisdError::EmptyPolicyName);
        }
        let id = p.id.clone();
        if self.policies.contains_key(&id) {
            return Err(AmavisdError::DuplicatePolicy(id.clone()));
        }
        self.policies.insert(id, p);
        Ok(())
    }

    pub fn policy_count(&self) -> usize {
        self.policies.len()
    }

    pub fn get_policy(&self, id: &str) -> Option<&Policy> {
        self.policies.get(id)
    }

    pub fn add_scan(&mut self, s: Scan) {
        self.scans.insert(s.id.clone(), s);
    }

    pub fn get_scan(&self, id: &str) -> Option<&Scan> {
        self.scans.get(id)
    }
    /// Iterate all policy entries in id-sorted order.
    pub fn policy_items(&self) -> impl Iterator<Item = &Policy> {
        self.policies.values()
    }
    /// Iterate all scan entries in id-sorted order.
    pub fn scan_items(&self) -> impl Iterator<Item = &Scan> {
        self.scans.values()
    }
    /// Persist all entities to `path` as tab-separated text.
    pub fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        let flat = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let mut out = String::new();
        for e in self.policies.values() {
            out.push_str(&format!(
                "T0\t{}\n",
                [flat(&e.id), flat(&e.name), flat(&e.action)].join("\t")
            ));
        }
        for e in self.scans.values() {
            out.push_str(&format!(
                "T1\t{}\n",
                [flat(&e.id), flat(&e.policy_id), flat(&e.result)].join("\t")
            ));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, out)
    }

    /// Load entities previously written by `save_to`.
    /// Missing files yield an empty manager; malformed lines are rejected.
    pub fn load_from(path: &std::path::Path) -> Result<Self, AmavisdError> {
        let mut m = Self::new("default");
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(m),
            Err(e) => return Err(AmavisdError::Io(e.to_string())),
        };
        for (lineno, line) in text.lines().enumerate() {
            let bad = || AmavisdError::CorruptLine(lineno + 1);
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                ["T0", rest @ ..] if rest.len() == 3 => {
                    let v: Vec<&str> = rest.to_vec();
                    m.add_policy(Policy {
                        id: v[0].to_string(),
                        name: v[1].to_string(),
                        action: v[2].to_string(),
                    })
                    .map_err(|_| bad())?;
                }
                ["T1", rest @ ..] if rest.len() == 3 => {
                    let v: Vec<&str> = rest.to_vec();
                    m.add_scan(Scan {
                        id: v[0].to_string(),
                        policy_id: v[1].to_string(),
                        result: v[2].to_string(),
                    });
                }
                _ => return Err(bad()),
            }
        }
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_aaa() {
        let a = Amavisd::new("Amavisd");
        assert_eq!(a.name, "Amavisd");
        assert_eq!(a.policy_count(), 0);
    }

    #[test]
    fn test_add_aaa() {
        let mut a = Amavisd::new("Amavisd");
        let policy = Policy {
            id: "p1".into(),
            name: "virus-scan".into(),
            action: "quarantine".into(),
        };
        a.add_policy(policy).unwrap();
        assert_eq!(a.policy_count(), 1);
    }

    #[test]
    fn test_empty_rejected_aaa() {
        let mut a = Amavisd::new("Amavisd");
        let policy = Policy {
            id: "x".into(),
            name: "".into(),
            action: "x".into(),
        };
        assert!(a.add_policy(policy).is_err());
    }

    #[test]
    fn test_duplicate_rejected_aaa() {
        let mut a = Amavisd::new("Amavisd");
        let policy = Policy {
            id: "x".into(),
            name: "X".into(),
            action: "x".into(),
        };
        a.add_policy(policy).unwrap();
        let policy2 = Policy {
            id: "x".into(),
            name: "X".into(),
            action: "x".into(),
        };
        assert!(a.add_policy(policy2).is_err());
    }
}
