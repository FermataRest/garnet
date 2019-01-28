// Copyright 2019 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use crate::{
    facets::{Facet, FacetId},
    geometry::{new_empty_bounds, Size},
    layout::{BoxConstraints, LayoutContext, LayoutResult},
};
use failure::Error;

#[derive(Default)]
pub struct FacetTree {
    pub root: FacetId,
    pub children: Vec<Vec<FacetId>>,
    parent: Vec<FacetId>,
}

impl FacetTree {
    pub fn alloc_facet(&mut self) -> FacetId {
        let id = self.children.len();
        self.children.push(vec![]);
        self.parent.push(id);
        id
    }

    pub fn append_child(&mut self, parent: FacetId, child: FacetId) {
        self.children[parent].push(child);
        self.parent[child] = parent;
    }
}

pub struct Setting {
    facets: Vec<Box<dyn Facet>>,
    pub tree: FacetTree,
    layout_context: LayoutContext,
}

impl Setting {
    pub fn new() -> Result<Setting, Error> {
        Ok(Setting {
            facets: Vec::new(),
            layout_context: LayoutContext::new(),
            tree: Default::default(),
        })
    }

    pub fn add(&mut self, facet: Box<Facet>, children: &[FacetId]) -> FacetId {
        let id = self.tree.alloc_facet();
        self.facets.push(facet);
        self.layout_context.bounds.push(new_empty_bounds());
        for &child in children {
            self.tree.append_child(id, child);
        }
        id
    }

    pub fn layout(&mut self, bc: &BoxConstraints, root: FacetId) {
        fn layout_rec(
            facets: &mut [Box<Facet>], layout_context: &mut LayoutContext, tree: &FacetTree,
            bc: &BoxConstraints, facet: FacetId,
        ) -> Size {
            let mut size = None;
            loop {
                let layout_res =
                    facets[facet].layout(bc, &tree.children[facet], size, layout_context);
                match layout_res {
                    LayoutResult::Size(size) => {
                        layout_context.bounds[facet].size = size;
                        return size;
                    }
                    LayoutResult::RequestChild(child, child_bc) => {
                        size = Some(layout_rec(facets, layout_context, tree, &child_bc, child));
                    }
                }
            }
        }

        if self.facets.is_empty() {
            return;
        }

        layout_rec(
            &mut self.facets,
            &mut self.layout_context,
            &self.tree,
            bc,
            root,
        );
    }
}
