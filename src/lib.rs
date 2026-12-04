// OneCoat Viewer — Copyright (C) 2026 the OneCoat authors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// This program is free software: you can redistribute it and/or modify it under the terms of the
// GNU General Public License as published by the Free Software Foundation, either version 3 of the
// License, or (at your option) any later version. It is distributed WITHOUT ANY WARRANTY; see the
// LICENSE file for details.

//! onecoat-viewer: a native, read-only viewer for xnotes `.xnote` files that refreshes itself when
//! the folder changes. The parts the window is built from are here, each testable on its own:
//! [note] reads a file, [ink] shapes strokes, [library] lists folders, [watch] notices changes.

pub mod ink;
pub mod inkwork;
pub mod library;
pub mod note;
pub mod pdf;
pub mod doc;
pub mod editor;
pub mod files;
pub mod ops;
pub mod sync;
pub mod pdfwork;
pub mod pinch;
pub mod watch;
pub mod app;
pub mod browse;
pub mod recent;
pub mod select;
pub mod view;
