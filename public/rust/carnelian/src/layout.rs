// Copyright 2019 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use crate::{
    facets::FacetId,
    geometry::{Bounds, Coord, Point, Size},
};
use num::clamp;

#[derive(Clone, Copy, Debug)]
pub struct BoxConstraints {
    pub min_width: Coord,
    pub max_width: Coord,
    pub min_height: Coord,
    pub max_height: Coord,
}

impl BoxConstraints {
    pub fn tight(size: Size) -> BoxConstraints {
        BoxConstraints {
            min_width: size.width,
            max_width: size.width,
            min_height: size.height,
            max_height: size.height,
        }
    }

    pub fn constrain(&self, size: Size) -> Size {
        Size::new(
            clamp(size.width, self.min_width, self.max_width),
            clamp(size.height, self.min_height, self.max_height),
        )
    }
}

pub struct LayoutContext {
    pub(crate) bounds: Vec<Bounds>,
}

impl LayoutContext {
    pub fn new() -> LayoutContext {
        LayoutContext { bounds: Vec::new() }
    }

    pub fn set_child_position(&mut self, child: FacetId, origin: Point) {
        self.bounds[child].origin = origin;
    }

    pub fn get_child_size(&self, child: FacetId) -> Size {
        self.bounds[child].size
    }
}

#[derive(Debug)]
pub enum LayoutResult {
    Size(Size),
    RequestChild(FacetId, BoxConstraints),
}
