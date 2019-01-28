// Copyright 2019 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use crate::{
    geometry::{Point, Size},
    layout::{BoxConstraints, LayoutContext, LayoutResult},
};

pub type FacetId = usize;

pub trait Facet : Send {
    fn layout(
        &mut self, bc: &BoxConstraints, children: &[FacetId], size: Option<Size>,
        layout_context: &mut LayoutContext,
    ) -> LayoutResult {
        if let Some(size) = size {
            // Maybe this is not necessary, rely on default value.
            layout_context.set_child_position(children[0], Point::new(0.0, 0.0));
            LayoutResult::Size(size)
        } else {
            LayoutResult::RequestChild(children[0], *bc)
        }
    }
}
