//! Configuration schema, defaults, migrations, safe recovery, and presets (Wave 2).

pub mod cap_shapes;
pub mod io;
pub mod migrate;
pub mod palettes;
pub mod paths;
pub mod presets;
pub mod schema;
pub mod theme_share;
pub mod transfer;

pub use cap_shapes::*;
pub use io::*;
pub use migrate::*;
pub use palettes::*;
pub use paths::*;
pub use presets::*;
pub use schema::*;
pub use theme_share::*;
pub use transfer::*;
