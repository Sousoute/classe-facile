//! Banque de la classe : chaque élève a un porte-monnaie (en euros fictifs)
//! crédité pour des comportements précis, un magasin de récompenses et un
//! coffre-fort collectif pour un objectif commun.
//!
//! Chaque mouvement garde son motif et sa date : c'est ce qui permet de dire à
//! un élève (ou à sa famille) *pourquoi* il a gagné, et pas seulement combien.

use crate::library::parse_date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Au-delà, les mouvements les plus anciens sont oubliés : une année scolaire
/// complète tient largement, sans alourdir le fichier de données.
const HISTORY_LIMIT: usize = 4000;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Motive {
    pub(crate) label: String,
    /// Positif : gain ; négatif : retrait.
    pub(crate) amount: i32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Reward {
    pub(crate) name: String,
    pub(crate) price: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Safe {
    pub(crate) goal_name: String,
    pub(crate) goal: u32,
    pub(crate) total: u32,
}

impl Default for Safe {
    fn default() -> Self {
        Self {
            goal_name: "Une récompense pour toute la classe".into(),
            goal: 50,
            total: 0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Gain,
    Retrait,
    Achat,
    /// Argent d'un élève déposé dans le coffre.
    Don,
    /// Mouvement du coffre sans élève (euro collectif, retrait, utilisation).
    Coffre,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Entry {
    /// Jour au format AAAA-MM-JJ.
    pub(crate) date: String,
    pub(crate) kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) student_id: Option<u64>,
    /// Toujours positif : le sens est donné par `kind`.
    pub(crate) amount: u32,
    #[serde(default)]
    pub(crate) label: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Bank {
    /// Solde de chaque élève, par identifiant.
    #[serde(default)]
    pub(crate) balances: BTreeMap<u64, u32>,
    #[serde(default = "default_motives")]
    pub(crate) motives: Vec<Motive>,
    #[serde(default = "default_rewards")]
    pub(crate) rewards: Vec<Reward>,
    #[serde(default)]
    pub(crate) safe: Safe,
    #[serde(default)]
    pub(crate) history: Vec<Entry>,
    /// Les absents ne valent que pour ce jour-là : la liste se vide le lendemain.
    #[serde(default)]
    pub(crate) absent_day: String,
    #[serde(default)]
    pub(crate) absents: Vec<u64>,
    /// Retirer de l'argent pour un comportement est possible, mais peut être coupé.
    #[serde(default = "default_true")]
    pub(crate) withdrawals: bool,
}

fn default_true() -> bool {
    true
}

impl Default for Bank {
    fn default() -> Self {
        Self {
            balances: BTreeMap::new(),
            motives: default_motives(),
            rewards: default_rewards(),
            safe: Safe::default(),
            history: vec![],
            absent_day: String::new(),
            absents: vec![],
            withdrawals: true,
        }
    }
}

pub(crate) fn default_motives() -> Vec<Motive> {
    let m = |label: &str, amount| Motive {
        label: label.into(),
        amount,
    };
    vec![
        m("Participation", 1),
        m("Entraide", 1),
        m("Effort", 1),
        m("Travail soigné", 1),
        m("Calme et concentration", 1),
        m("Bavardage", -1),
        m("Oubli de matériel", -1),
        m("Travail non fait", -1),
    ]
}

pub(crate) fn default_rewards() -> Vec<Reward> {
    let r = |name: &str, price| Reward {
        name: name.into(),
        price,
    };
    vec![
        r("Choisir sa place pour une heure", 5),
        r("Choisir le texte de la dictée", 8),
        r("Lire son livre pendant 10 minutes", 10),
        r("Joker : un exercice en moins", 15),
    ]
}

/// « 23 € » → « 2 billets de 10 € et 3 pièces de 1 € ».
pub(crate) fn split(amount: u32) -> String {
    let plural = |n: u32, word: &str| format!("{n} {word}{}", if n > 1 { "s" } else { "" });
    let (notes, coins) = (amount / 10, amount % 10);
    let mut parts = vec![];
    if notes > 0 {
        parts.push(format!("{} de 10 €", plural(notes, "billet")));
    }
    if coins > 0 {
        parts.push(format!("{} de 1 €", plural(coins, "pièce")));
    }
    if parts.is_empty() {
        "rien pour le moment".into()
    } else {
        parts.join(" et ")
    }
}

/// Résumé des gains et retraits d'un élève sur une période.
#[derive(Default, Debug, PartialEq)]
pub(crate) struct Summary {
    pub(crate) gained: u32,
    pub(crate) lost: u32,
    pub(crate) spent: u32,
    pub(crate) given: u32,
}

impl Bank {
    pub(crate) fn balance(&self, id: u64) -> u32 {
        self.balances.get(&id).copied().unwrap_or(0)
    }

    fn record(
        &mut self,
        date: &str,
        kind: Kind,
        student_id: Option<u64>,
        amount: u32,
        label: &str,
    ) {
        self.history.push(Entry {
            date: date.into(),
            kind,
            student_id,
            amount,
            label: label.trim().into(),
        });
        if self.history.len() > HISTORY_LIMIT {
            let excess = self.history.len() - HISTORY_LIMIT;
            self.history.drain(..excess);
        }
    }

    /// Crédite chaque élève de `amount` €.
    pub(crate) fn credit(&mut self, ids: &[u64], amount: u32, label: &str, date: &str) {
        if amount == 0 {
            return;
        }
        for &id in ids {
            *self.balances.entry(id).or_default() += amount;
            self.record(date, Kind::Gain, Some(id), amount, label);
        }
    }

    /// Retire jusqu'à `amount` € : un porte-monnaie ne descend jamais sous zéro.
    /// Renvoie ce qui a vraiment été retiré.
    pub(crate) fn debit(&mut self, id: u64, amount: u32, label: &str, date: &str) -> u32 {
        let taken = amount.min(self.balance(id));
        if taken > 0 {
            *self.balances.entry(id).or_default() -= taken;
            self.record(date, Kind::Retrait, Some(id), taken, label);
        }
        taken
    }

    /// Applique un motif : gain s'il est positif, retrait s'il est négatif.
    /// Renvoie le mouvement réel (négatif pour un retrait).
    pub(crate) fn apply(&mut self, id: u64, motive: &Motive, date: &str) -> i64 {
        if motive.amount >= 0 {
            self.credit(&[id], motive.amount as u32, &motive.label, date);
            i64::from(motive.amount)
        } else {
            -i64::from(self.debit(id, motive.amount.unsigned_abs(), &motive.label, date))
        }
    }

    /// Achète la récompense `index` pour l'élève.
    pub(crate) fn buy(&mut self, id: u64, index: usize, date: &str) -> Result<u32, String> {
        let reward = self
            .rewards
            .get(index)
            .cloned()
            .ok_or("Cette récompense n’existe plus.")?;
        let balance = self.balance(id);
        if balance < reward.price {
            return Err(format!(
                "Il manque {} € pour « {} ».",
                reward.price - balance,
                reward.name
            ));
        }
        self.balances.insert(id, balance - reward.price);
        self.record(date, Kind::Achat, Some(id), reward.price, &reward.name);
        Ok(balance - reward.price)
    }

    /// Un élève dépose de son argent dans le coffre de la classe.
    pub(crate) fn donate(&mut self, id: u64, amount: u32, date: &str) -> Result<(), String> {
        if amount == 0 {
            return Err("Choisissez un montant.".into());
        }
        let balance = self.balance(id);
        if balance < amount {
            return Err(format!("Le porte-monnaie ne contient que {balance} €."));
        }
        self.balances.insert(id, balance - amount);
        self.safe.total += amount;
        self.record(date, Kind::Don, Some(id), amount, "Don au coffre");
        Ok(())
    }

    /// Ajoute (ou retire, si négatif) de l'argent au coffre, sans élève.
    pub(crate) fn safe_change(&mut self, delta: i64, label: &str, date: &str) {
        let before = self.safe.total;
        let after = (i64::from(before) + delta).clamp(0, i64::from(u32::MAX)) as u32;
        if after == before {
            return;
        }
        self.safe.total = after;
        let label = if after > before {
            label.to_owned()
        } else {
            format!("− {label}")
        };
        self.record(date, Kind::Coffre, None, after.abs_diff(before), &label);
    }

    pub(crate) fn goal_reached(&self) -> bool {
        self.safe.goal > 0 && self.safe.total >= self.safe.goal
    }

    /// Absents du jour `today` (la liste d'un autre jour ne compte plus).
    pub(crate) fn absents_on(&self, today: &str) -> &[u64] {
        if self.absent_day == today {
            &self.absents
        } else {
            &[]
        }
    }

    pub(crate) fn is_absent(&self, id: u64, today: &str) -> bool {
        self.absents_on(today).contains(&id)
    }

    pub(crate) fn toggle_absent(&mut self, id: u64, today: &str) {
        if self.absent_day != today {
            self.absent_day = today.into();
            self.absents.clear();
        }
        if let Some(pos) = self.absents.iter().position(|&a| a == id) {
            self.absents.remove(pos);
        } else {
            self.absents.push(id);
        }
    }

    /// Mouvements d'un élève depuis `since` (inclus), ou depuis toujours.
    pub(crate) fn summary(&self, id: u64, since: Option<&str>) -> Summary {
        let from = since.and_then(parse_date);
        let mut s = Summary::default();
        for e in &self.history {
            if e.student_id != Some(id) {
                continue;
            }
            if let Some(from) = from
                && parse_date(&e.date).is_none_or(|d| d < from)
            {
                continue;
            }
            match e.kind {
                Kind::Gain => s.gained += e.amount,
                Kind::Retrait => s.lost += e.amount,
                Kind::Achat => s.spent += e.amount,
                Kind::Don => s.given += e.amount,
                Kind::Coffre => {}
            }
        }
        s
    }

    /// Motifs d'un élève, du plus fréquent au moins fréquent : (motif, gain ?, nombre de fois).
    pub(crate) fn motive_counts(&self, id: u64) -> Vec<(String, bool, u32)> {
        let mut counts: Vec<(String, bool, u32)> = vec![];
        for e in &self.history {
            if e.student_id != Some(id) || !matches!(e.kind, Kind::Gain | Kind::Retrait) {
                continue;
            }
            let label = if e.label.is_empty() {
                "Sans motif".to_owned()
            } else {
                e.label.clone()
            };
            let gain = e.kind == Kind::Gain;
            match counts
                .iter_mut()
                .find(|(l, g, _)| *l == label && *g == gain)
            {
                Some(c) => c.2 += 1,
                None => counts.push((label, gain, 1)),
            }
        }
        counts.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)).then(a.0.cmp(&b.0)));
        counts
    }

    /// Efface toute trace d'un élève (suppression, RGPD).
    pub(crate) fn forget_student(&mut self, id: u64) {
        self.balances.remove(&id);
        self.absents.retain(|&a| a != id);
        self.history.retain(|e| e.student_id != Some(id));
    }

    /// Vide porte-monnaie, coffre et historique ; garde motifs et magasin.
    pub(crate) fn reset_money(&mut self) {
        self.balances.clear();
        self.safe.total = 0;
        self.history.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: &str = "2026-12-07";

    #[test]
    fn credit_debit_never_below_zero() {
        let mut bank = Bank::default();
        bank.credit(&[1, 2], 3, "Participation", DAY);
        assert_eq!((bank.balance(1), bank.balance(2)), (3, 3));
        assert_eq!(bank.debit(1, 5, "Bavardage", DAY), 3);
        assert_eq!(bank.balance(1), 0);
        // Rien à retirer : aucune ligne d'historique inutile.
        let before = bank.history.len();
        assert_eq!(bank.debit(1, 1, "Bavardage", DAY), 0);
        assert_eq!(bank.history.len(), before);
        let motive = Motive {
            label: "Oubli".into(),
            amount: -2,
        };
        assert_eq!(bank.apply(2, &motive, DAY), -2);
        assert_eq!(bank.balance(2), 1);
    }

    #[test]
    fn buying_and_donating() {
        let mut bank = Bank::default();
        bank.credit(&[7], 12, "", DAY);
        let price = bank.rewards[1].price;
        assert_eq!(bank.buy(7, 1, DAY), Ok(12 - price));
        assert!(bank.buy(7, 3, DAY).unwrap_err().contains("Il manque"));
        assert!(bank.buy(7, 99, DAY).is_err());
        bank.donate(7, 2, DAY).unwrap();
        assert_eq!(bank.safe.total, 2);
        assert_eq!(bank.balance(7), 12 - price - 2);
        assert!(bank.donate(7, 100, DAY).is_err());
        let s = bank.summary(7, None);
        assert_eq!(
            s,
            Summary {
                gained: 12,
                lost: 0,
                spent: price,
                given: 2
            }
        );
    }

    #[test]
    fn safe_goal_and_withdrawal() {
        let mut bank = Bank::default();
        bank.safe.goal = 3;
        bank.safe_change(2, "Euro collectif", DAY);
        assert!(!bank.goal_reached());
        bank.safe_change(1, "Euro collectif", DAY);
        assert!(bank.goal_reached());
        bank.safe_change(-10, "Récompense utilisée", DAY);
        assert_eq!(bank.safe.total, 0);
        assert_eq!(bank.history.last().unwrap().amount, 3);
        // Coffre vide : retirer ne laisse aucune trace.
        let n = bank.history.len();
        bank.safe_change(-1, "Retrait", DAY);
        assert_eq!(bank.history.len(), n);
    }

    #[test]
    fn absents_last_one_day() {
        let mut bank = Bank::default();
        bank.toggle_absent(4, DAY);
        bank.toggle_absent(5, DAY);
        bank.toggle_absent(5, DAY);
        assert!(bank.is_absent(4, DAY));
        assert!(!bank.is_absent(5, DAY));
        assert!(!bank.is_absent(4, "2026-12-08"));
        bank.toggle_absent(6, "2026-12-08");
        assert_eq!(bank.absents_on("2026-12-08"), &[6]);
    }

    #[test]
    fn week_summary_and_motives() {
        let mut bank = Bank::default();
        bank.credit(&[1], 1, "Entraide", "2026-11-20");
        bank.credit(&[1], 1, "Participation", "2026-12-03");
        bank.credit(&[1], 1, "Participation", "2026-12-07");
        bank.debit(1, 1, "Bavardage", "2026-12-07");
        let week = bank.summary(1, Some("2026-12-01"));
        assert_eq!((week.gained, week.lost), (2, 1));
        let counts = bank.motive_counts(1);
        assert_eq!(counts[0], ("Participation".into(), true, 2));
        assert_eq!(counts.len(), 3);
    }

    #[test]
    fn forgetting_and_reset() {
        let mut bank = Bank::default();
        bank.credit(&[1, 2], 2, "", DAY);
        bank.toggle_absent(1, DAY);
        bank.forget_student(1);
        assert_eq!(bank.balance(1), 0);
        assert!(bank.history.iter().all(|e| e.student_id != Some(1)));
        assert!(!bank.is_absent(1, DAY));
        bank.donate(2, 1, DAY).unwrap();
        bank.reset_money();
        assert_eq!(
            (bank.balance(2), bank.safe.total, bank.history.len()),
            (0, 0, 0)
        );
        assert_eq!(bank.rewards, default_rewards());
    }

    #[test]
    fn money_in_words() {
        assert_eq!(split(0), "rien pour le moment");
        assert_eq!(split(1), "1 pièce de 1 €");
        assert_eq!(split(23), "2 billets de 10 € et 3 pièces de 1 €");
        assert_eq!(split(10), "1 billet de 10 €");
    }

    #[test]
    fn old_files_get_a_default_bank() {
        let bank: Bank = serde_json::from_str("{}").unwrap();
        assert_eq!(bank, Bank::default());
        let mut bank = Bank::default();
        bank.credit(&[42], 3, "Effort", DAY);
        let json = serde_json::to_string(&bank).unwrap();
        let back: Bank = serde_json::from_str(&json).unwrap();
        assert_eq!(back, bank);
    }
}
