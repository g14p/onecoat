// OneCoat Viewer — Copyright (C) 2026 the OneCoat authors
// Portions: Copyright (c) 2026 Shardul Vikram Singh (the xnotes app, MIT) and others; see
// THIRD-PARTY-NOTICES.txt.
// SPDX-License-Identifier: GPL-3.0-or-later
//
// This program is free software: you can redistribute it and/or modify it under the terms of the
// GNU General Public License as published by the Free Software Foundation, either version 3 of the
// License, or (at your option) any later version. It is distributed WITHOUT ANY WARRANTY; see the
// LICENSE file for details.

//! onecoat-viewer: a native editor for xnotes `.xnote` files that keeps in step with the folder as
//! it changes. The parts the window is built from are here, each testable on its own: [note] reads
//! a file, [ink] shapes strokes, [library] lists folders, [watch] notices changes, [sync] merges
//! what other devices change, [view] and [smooth] scroll and zoom, [settings] and [search].

pub mod desktop;
pub mod inputlog;
pub mod ink;
pub mod markers;
pub mod inkfollow;
pub mod inkwork;
pub mod library;
pub mod opener;
pub mod overflowstop;
pub mod panes;
pub mod note;
pub mod pdf;
pub mod doc;
pub mod editor;
pub mod files;
pub mod ops;
pub mod sync;
pub mod tribe;
pub mod pdfwork;
pub mod pagepool;
pub mod pencil;
pub mod penicon;
pub mod tooth;
pub mod gpupencil;
pub mod layering;
pub mod draw;
pub mod pdfexport;
pub mod colorkeys;
pub mod notepick;
pub mod pinch;
pub mod watch;
pub mod about;
pub mod app;
pub mod browse;
pub mod recent;
pub mod icons;
pub mod select;
pub mod view;
pub mod pagefit;
pub mod profile;
pub mod usage;
pub mod shortcutpdf;
pub mod platform;
pub mod settingslist;
pub mod metrics;
pub mod modes;
pub mod split;
pub mod splitmarks;
pub mod clip;
pub mod commands;
pub mod share;
pub mod howto;
pub mod mascot;
pub mod zoomtext;
pub mod keyseq;
pub mod tapdraw;
pub mod settings;
pub mod search;
pub mod when;
pub mod template;
pub mod templatework;
pub mod create;
pub mod finder;
pub mod flow;
pub mod flowdraw;
pub mod flowedit;
pub mod flowrules;
pub mod help;
pub mod focuskeys;
pub mod inkcapture;
pub mod flowfonts;
pub mod flowlayout;
pub mod flowpaint;
pub mod flowtype;
pub mod flowview;
pub mod vimkeys;
pub mod desks;
pub mod noteorder;
