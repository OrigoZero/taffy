//! Tests for the width a row takes where nothing stretches it: its fit-content size, which is its
//! max-content size brought down to the width there is and never under what its items can shrink to.
//! The expected numbers are what Chrome gives the same boxes.
#[cfg(test)]
mod row_fit_content {
    use taffy::compute_leaf_layout;
    use taffy::prelude::*;
    use taffy::{Overflow, Point};

    /// A run of text: `longest` wide on one line of 10, wrapping down to `word`.
    #[derive(Clone, Copy)]
    struct Text {
        longest: f32,
        word: f32,
    }

    /// The width and the height of the text in a line of `room`.
    fn wrapped(known: Size<Option<f32>>, room: Size<AvailableSpace>, text: Text) -> Size<f32> {
        let width = known.width.unwrap_or(match room.width {
            AvailableSpace::MinContent => text.word,
            AvailableSpace::MaxContent => text.longest,
            AvailableSpace::Definite(room) => room.clamp(text.word, text.longest),
        });
        let lines = (text.longest / width.max(text.word)).ceil();
        Size { width, height: known.height.unwrap_or(lines * 10.0) }
    }

    /// Lays `row` (of the style `row_style`, holding `texts` of the style `text_style`) out in a
    /// column 200 wide that aligns what it holds by `align`. The answer is the row's left edge, width
    /// and height, and the width of each text.
    fn row_in_column(
        align: AlignItems,
        row_style: Style,
        text_style: Style,
        texts: &[Text],
    ) -> ((f32, f32, f32), Vec<f32>) {
        let mut tree: TaffyTree<Text> = TaffyTree::new();
        let leaves: Vec<NodeId> =
            texts.iter().map(|text| tree.new_leaf_with_context(text_style.clone(), *text).unwrap()).collect();
        let row = tree.new_with_children(row_style, &leaves).unwrap();
        let column = tree
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    align_items: align.into(),
                    size: Size { width: length(200.0), height: auto() },
                    ..Default::default()
                },
                &[row],
            )
            .unwrap();
        tree.compute_layout_with_measure(column, Size::MAX_CONTENT, |inputs, _, text, style| {
            let text = text.copied();
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, room| text.map_or(Size::ZERO, |text| wrapped(known, room, text)),
            )
        })
        .unwrap();
        let at = tree.layout(row).unwrap();
        (
            (at.location.x, at.size.width, at.size.height),
            leaves.iter().map(|leaf| tree.layout(*leaf).unwrap().size.width).collect(),
        )
    }

    fn row() -> Style {
        Style { display: Display::Flex, ..Default::default() }
    }

    const LONG: Text = Text { longest: 500.0, word: 50.0 };
    const SHORT: Text = Text { longest: 80.0, word: 40.0 };

    #[test]
    fn text_in_a_row_wraps_at_the_width_there_is() {
        for align in [AlignItems::FLEX_START, AlignItems::CENTER, AlignItems::FLEX_END] {
            let (at, texts) = row_in_column(align, row(), Style::default(), &[LONG]);
            assert_eq!(at, (0.0, 200.0, 30.0), "{align:?}");
            assert_eq!(texts, [200.0], "{align:?}");
        }
    }

    #[test]
    fn a_row_that_fits_is_as_wide_as_its_items() {
        let (at, texts) = row_in_column(AlignItems::CENTER, row(), Style::default(), &[SHORT]);
        assert_eq!(at, (60.0, 80.0, 10.0));
        assert_eq!(texts, [80.0]);
    }

    #[test]
    fn a_row_is_never_under_what_its_items_shrink_to() {
        let firm = Text { longest: 300.0, word: 300.0 };
        let (at, texts) = row_in_column(AlignItems::CENTER, row(), Style::default(), &[firm]);
        assert_eq!(at, (-50.0, 300.0, 10.0));
        assert_eq!(texts, [300.0]);

        // A stated width stands, and so does a basis that does not shrink.
        let wide = Style { size: Size { width: length(120.0), height: auto() }, ..Default::default() };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, row(), wide, &[SHORT, SHORT]);
        assert_eq!(at, (0.0, 240.0, 10.0));
        assert_eq!(texts, [120.0, 120.0]);
        let keeps_its_basis = Style { flex_basis: length(300.0), flex_shrink: 0.0, ..Default::default() };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, row(), keeps_its_basis, &[SHORT]);
        assert_eq!(at, (0.0, 300.0, 10.0));
        assert_eq!(texts, [300.0]);
    }

    #[test]
    fn a_row_counts_an_item_at_its_own_limits() {
        let narrow = Style { max_size: Size { width: length(90.0), height: auto() }, ..Default::default() };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, row(), narrow, &[LONG, SHORT]);
        assert_eq!((at.0, at.1), (0.0, 170.0));
        assert_eq!(texts, [90.0, 80.0]);
        let wide = Style { min_size: Size { width: length(300.0), height: auto() }, ..Default::default() };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, row(), wide, &[SHORT]);
        assert_eq!((at.0, at.1), (0.0, 300.0));
        assert_eq!(texts, [300.0]);
    }

    #[test]
    fn a_clipped_text_wraps_down_to_its_own_least_width() {
        let clipped = Style { overflow: Point { x: Overflow::Hidden, y: Overflow::Hidden }, ..Default::default() };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, row(), clipped.clone(), &[LONG]);
        assert_eq!(at, (0.0, 200.0, 30.0));
        assert_eq!(texts, [200.0]);
        let firm = Text { longest: 300.0, word: 300.0 };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, row(), clipped, &[firm]);
        assert_eq!(at, (0.0, 300.0, 10.0));
        assert_eq!(texts, [300.0]);
    }

    #[test]
    fn a_share_of_a_row_is_a_share_of_the_width_it_ends_at() {
        let half = Style { size: Size { width: percent(0.5), height: auto() }, ..Default::default() };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, row(), half, &[LONG]);
        assert_eq!((at.0, at.1), (0.0, 200.0));
        assert_eq!(texts, [100.0]);
    }

    #[test]
    fn a_rows_padding_and_margin_are_inside_the_width_there_is() {
        let padded = Style { padding: length(10.0), margin: length(5.0), ..row() };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, padded.clone(), Style::default(), &[LONG]);
        assert_eq!((at.0, at.1), (5.0, 190.0));
        assert_eq!(texts, [170.0]);

        let wrapping = Style { flex_wrap: FlexWrap::Wrap, ..padded };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, wrapping, Style::default(), &[SHORT, SHORT, SHORT]);
        assert_eq!(at, (5.0, 190.0, 40.0));
        assert_eq!(texts, [80.0, 80.0, 80.0]);
    }

    #[test]
    fn a_wrapping_row_with_one_long_text_wraps_the_text() {
        let wrapping = Style { flex_wrap: FlexWrap::Wrap, ..row() };
        let (at, texts) = row_in_column(AlignItems::FLEX_START, wrapping, Style::default(), &[SHORT, LONG]);
        assert_eq!(at, (0.0, 200.0, 40.0));
        assert_eq!(texts, [80.0, 200.0]);
    }
}
