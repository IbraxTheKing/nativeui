//! Différence minimale entre deux listes, pour les mises à jour
//! incrémentales des listes et arborescences natives (`ListItemsSplice`).

use std::ops::Range;

/// Remplacement qui transforme `old` en `new` en gardant leur préfixe et
/// leur suffixe communs : retirer `remove` éléments de `old` à partir de
/// `index`, puis insérer `new[insert]` à cet endroit.
#[derive(Clone, PartialEq, Eq, Debug)]
#[allow(missing_docs)]
pub struct Splice {
    pub index: usize,
    pub remove: usize,
    pub insert: Range<usize>,
}

impl Splice {
    /// `None` si les deux listes sont identiques.
    pub fn between<T: PartialEq>(old: &[T], new: &[T]) -> Option<Splice> {
        let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let max_suffix = old.len().min(new.len()) - prefix;
        let suffix = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take(max_suffix)
            .take_while(|(a, b)| a == b)
            .count();
        let remove = old.len() - prefix - suffix;
        let insert = prefix..new.len() - suffix;
        (remove > 0 || !insert.is_empty()).then_some(Splice {
            index: prefix,
            remove,
            insert,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Splice;

    #[test]
    fn splice_keeps_common_prefix_and_suffix() {
        assert_eq!(Splice::between(&[1, 2, 3], &[1, 2, 3]), None);
        assert_eq!(
            Splice::between(&[1, 2, 3], &[1, 9, 3]),
            Some(Splice {
                index: 1,
                remove: 1,
                insert: 1..2
            })
        );
        assert_eq!(
            Splice::between(&[1, 3], &[1, 2, 2, 3]),
            Some(Splice {
                index: 1,
                remove: 0,
                insert: 1..3
            })
        );
        assert_eq!(
            Splice::between(&[1, 2, 2, 3], &[1, 3]),
            Some(Splice {
                index: 1,
                remove: 2,
                insert: 1..1
            })
        );
        // Préfixe et suffixe ne se chevauchent pas : [1,1] → [1].
        assert_eq!(
            Splice::between(&[1, 1], &[1]),
            Some(Splice {
                index: 1,
                remove: 1,
                insert: 1..1
            })
        );
        assert_eq!(
            Splice::between::<i32>(&[], &[4]),
            Some(Splice {
                index: 0,
                remove: 0,
                insert: 0..1
            })
        );
    }
}
