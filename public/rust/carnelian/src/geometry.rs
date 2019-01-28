// Copyright 2019 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use euclid;

pub type Coord = f32;
pub type Bounds = euclid::Rect<Coord>;
pub type Point = euclid::Point2D<Coord>;
pub type Size = euclid::Size2D<Coord>;

pub fn new_empty_bounds() -> Bounds {
    Bounds::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0))
}
