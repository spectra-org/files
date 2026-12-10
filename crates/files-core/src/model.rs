//! The files app's wire types: what the window draws (rows, the view,
//! previews, tasks, questions) and the small `FilesInfo` a host may see.

mod ask;
mod info;
mod nextcloud;
mod phone;
mod pick;
mod place;
mod row;
mod settings;
mod spot;
mod task;
mod view;

pub use ask::*;
pub use info::*;
pub use nextcloud::*;
pub use phone::*;
pub use pick::*;
pub use place::*;
pub use row::*;
pub use settings::*;
pub use spot::*;
pub use task::*;
pub use view::*;
