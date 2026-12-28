//! Lists are changed where they stand. A new model would rebuild every element of the list,
//! and a button rebuilt under the pointer loses the next click.

use slint::{Model, ModelRc, VecModel};

/// Puts `items` into `current`. `Some` is a model to set in its place, needed only when the
/// number of rows changed.
#[must_use]
pub fn sync<T: Clone + PartialEq + 'static>(current: &ModelRc<T>, items: Vec<T>) -> Option<ModelRc<T>> {
    if current.row_count() != items.len() {
        return Some(ModelRc::new(VecModel::from(items)));
    }
    for (row, item) in items.into_iter().enumerate() {
        if current.row_data(row).as_ref() != Some(&item) {
            current.set_row_data(row, item);
        }
    }
    None
}

/// Sets a list property of the window.
macro_rules! show {
    ($app:ident, $get:ident, $set:ident, $items:expr) => {
        if let Some(model) = crate::models::sync(&$app.$get(), $items) {
            $app.$set(model);
        }
    };
}
pub(crate) use show;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_the_same_length_is_changed_in_place() {
        let model = ModelRc::new(VecModel::from(vec![1, 2]));
        assert!(sync(&model, vec![1, 3]).is_none());
        assert_eq!(model.row_data(1), Some(3));
        assert_eq!(sync(&model, vec![1]).map(|m| m.row_count()), Some(1));
    }
}
