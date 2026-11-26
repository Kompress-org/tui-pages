// src/runtime/mod.rs
mod keymap_view;
mod report;

pub use keymap_view::{LiveActionMacro, LiveBinding, LiveBindingTarget};
pub use report::{RuntimeBindingNotice, RuntimeKeybindingReport};

#[cfg(feature = "canvas")]
use crate::canvas::CanvasMutation;
use crate::command::{CommandHint, CommandRegistry, CommandResolver, CommandResponse};
use crate::focus::{FocusController, FocusIntent, FocusManager, FocusTarget, FocusWrap};
use crate::input::routing::{InputRouter, LayerOwner, LayerResult, RoutingResult, layer_order};
use crate::input::{InputHint, InputPipeline, InputRegistry, KeyChord, KeyMap, parse_binding};
use crate::interaction::{ActionExecution, ActionRouting, ActionTicket, RoutingOutcome};
use crate::keybindings::{
    ActionMacroError, ActionMacroRegistry, ActionMacroResume, BindingStore, BindingTarget,
    KeybindingConfig, KeybindingConfigError, KeybindingInheritance, KeybindingReport,
    KeybindingSources, NavigationAction,
};
use crate::navigation::{BufferState, PaneSplit};
use crossterm::event::{Event, KeyEvent};
#[cfg(feature = "command-line")]
use ratatui::layout::{Constraint, Layout, Rect};
use std::borrow::Cow;
#[cfg(feature = "canvas")]
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;
#[cfg(feature = "canvas")]
use std::rc::Rc;

include!("types.rs");
include!("hooks.rs");
include!("app.rs");
include!("tests.rs");
