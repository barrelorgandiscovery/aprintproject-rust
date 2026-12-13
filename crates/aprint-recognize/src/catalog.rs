//! Cartons that have a picture and a truth book, grouped as a test set.
//!
//! Paths are relative to the contributions folder. They are not copied into
//! this repository.

/// One carton the trainer can open and score.
pub struct TestCarton {
    /// Collection this carton belongs to.
    pub set: &'static str,
    /// Name shown in the window.
    pub name: &'static str,
    /// `.bookimage` path, relative to the contributions folder.
    pub image: &'static str,
    /// Truth `.book` path, relative to the contributions folder.
    pub truth: &'static str,
}

/// The 2021-04 numerisations set. Each tune has one picture and one truth book.
pub fn test_cartons() -> &'static [TestCarton] {
    NUMERISATIONS
}

const SET: &str = "2021-04 numerisations";

const NUMERISATIONS: &[TestCarton] = &[
    TestCarton {
        set: SET,
        name: "Les pantins",
        image: "plf/2021-04_numerisations/Les pantins/lespantins.bookimage",
        truth: "plf/2021-04_numerisations/Les pantins/lespantins.book",
    },
    TestCarton {
        set: SET,
        name: "A Barbizon",
        image: "plf/2021-04_numerisations/A Barbizon (Coup de soleil)/Abarbizon.bookimage",
        truth: "plf/2021-04_numerisations/A Barbizon (Coup de soleil)/abarbizon.book",
    },
    TestCarton {
        set: SET,
        name: "Barcelonna",
        image: "plf/2021-04_numerisations/Barcelonna/barcelona.bookimage",
        truth: "plf/2021-04_numerisations/Barcelonna/barcelona (base).book",
    },
    TestCarton {
        set: SET,
        name: "Constantinople",
        image: "plf/2021-04_numerisations/Constantinople/constantinople10.bookimage",
        truth: "plf/2021-04_numerisations/Constantinople/constantinople assemblage 12 .book",
    },
    TestCarton {
        set: SET,
        name: "Au son des mandolines",
        image: "plf/2021-04_numerisations/Au son des mandolines/ausondesmandolines2.bookimage",
        truth: "plf/2021-04_numerisations/Au son des mandolines/ausondesmandolines2(enchainé)(bon sens).book",
    },
    TestCarton {
        set: SET,
        name: "Si tous les cocus",
        image: "plf/2021-04_numerisations/Si tous les cocus/sitouslescocus.bookimage",
        truth: "plf/2021-04_numerisations/Si tous les cocus/sitouslescocus (poncifs).book",
    },
    TestCarton {
        set: SET,
        name: "Nuits de Rio",
        image: "plf/2021-04_numerisations/nuits de rio/nuitsderio2.bookimage",
        truth: "plf/2021-04_numerisations/nuits de rio/nuitsderio2 (poncifs).book",
    },
    TestCarton {
        set: SET,
        name: "Place Blanche",
        image: "plf/2021-04_numerisations/Place Blanche/Place blanche.bookimage",
        truth: "plf/2021-04_numerisations/Place Blanche/place blanche.book",
    },
    TestCarton {
        set: SET,
        name: "Carillon printanier",
        image: "plf/2021-04_numerisations/Carillon Printannier/carillonprintannier1.bookimage",
        truth: "plf/2021-04_numerisations/Carillon Printannier/carillonprintannier1.book",
    },
    TestCarton {
        set: SET,
        name: "Rosina",
        image: "plf/2021-04_numerisations/Rosina/rosina.bookimage",
        truth: "plf/2021-04_numerisations/Rosina/rosina poncifs .book",
    },
    TestCarton {
        set: SET,
        name: "Boulègue pas lou bateau",
        image: "plf/2021-04_numerisations/Boulegue pas lou bateau/bouleguepasloubateau.bookimage",
        truth: "plf/2021-04_numerisations/Boulegue pas lou bateau/boulegue pas lou bateau(poncifs).book",
    },
    TestCarton {
        set: SET,
        name: "Dolorita",
        image: "plf/2021-04_numerisations/Dolorita/dolorita.bookimage",
        truth: "plf/2021-04_numerisations/Dolorita/dolorita(poncifs).book",
    },
    TestCarton {
        set: SET,
        name: "On ne peut pas quitter Paris",
        image: "plf/2021-04_numerisations/On ne peut pas quitter Paris/Onnepeutpasquitterparis2.bookimage",
        truth: "plf/2021-04_numerisations/On ne peut pas quitter Paris/onnepeutpasquitterparis2(poncifs) .book",
    },
    TestCarton {
        set: SET,
        name: "Venez avec moi",
        image: "plf/2021-04_numerisations/Venez avec moi/Venezavecmoi.bookimage",
        truth: "plf/2021-04_numerisations/Venez avec moi/venezavecmoi(poncifs).book",
    },
    TestCarton {
        set: SET,
        name: "Mon Paris",
        image: "plf/2021-04_numerisations/Mon Paris/Monparis.bookimage",
        truth: "plf/2021-04_numerisations/Mon Paris/Mon Paris 0.book",
    },
    TestCarton {
        set: SET,
        name: "Simple et jolie",
        image: "plf/2021-04_numerisations/Simple et jolie (corrigé JC)/simpleetjolie1.bookimage",
        truth: "plf/2021-04_numerisations/Simple et jolie (corrigé JC)/simpleetjolie(poncifs).book",
    },
    TestCarton {
        set: SET,
        name: "Au joyeux Tyrol",
        image: "plf/2021-04_numerisations/Au joyeu Tyrol/Au joyeux Tyrol.bookimage",
        truth: "plf/2021-04_numerisations/Au joyeu Tyrol/Au joyeux Tyrol.book",
    },
];

/// Index of the carton whose picture path is a suffix of `path`.
pub fn carton_index(path: &std::path::Path) -> Option<usize> {
    test_cartons()
        .iter()
        .position(|carton| path.ends_with(carton.image))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tune_is_listed_once_with_a_picture_and_a_book() {
        let cartons = test_cartons();
        assert!(cartons.len() >= 17);
        let mut names: Vec<&str> = cartons.iter().map(|carton| carton.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), cartons.len());
        assert!(cartons.iter().any(|carton| carton.name == "Les pantins"));
        assert!(cartons.iter().all(|carton| carton.set == SET));
        for carton in cartons {
            assert!(carton.image.ends_with(".bookimage"));
            assert!(carton.truth.ends_with(".book"));
            assert!(!carton.image.starts_with('/'));
            assert!(!carton.truth.starts_with('/'));
        }
    }
}
