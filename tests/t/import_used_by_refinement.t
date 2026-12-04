// A trait imported only so that a refinement can call its measure is used:
// without the `use`, `g.size()` isn't a measure (step 116; until then the
// lint said the import was unused).
mod shape {
    pub trait Shaped {
        #[measure]
        fn size(&self) -> usize;
    }

    #[derive(Discard)]
    pub struct Grid { n: usize }

    impl Grid {
        pub fn two() -> { g: Grid | g.size() == 2 } with {} { Grid { n: 2 } }
    }

    impl Shaped for Grid {
        #[measure]
        fn size(&self) -> usize { self.n }
    }
}

use shape::Grid;
use shape::Shaped as _;

fn keep(g: { g: &Grid | g.size() == 2 }) -> u8 with {} {
    let _ = g;
    2
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let g = Grid::two();
    out.line(&keep(&g))?; // expect: 2
    Ok(())
}
