//! Drawing after a tap on a touchpad (INTENTIONS 102), for touchpads that otherwise need a
//! click held down to draw. A tap arms the pen; moving within [ARM_MS] draws from where the
//! tap was, without a button held. A touchpad reports no finger lifting, so the stroke ends
//! when the pointer rests for [PAUSE_MS], at the next tap, or when a button is pressed.
//! A tap that no move follows leaves a dot, as a click does. Both times can be set
//! (Settings → Tools; the defaults are [ARM_MS] and [PAUSE_MS]).
//!
//! Times are milliseconds on any clock that only goes forward; positions are screen points.

/// How long after a tap a move still starts a stroke.
pub const ARM_MS: f64 = 500.0;
/// How long the pointer may rest before the stroke ends.
pub const PAUSE_MS: f64 = 300.0;

/// What the canvas is to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    None,
    /// Leave a dot at the tap.
    Dot([f32; 2]),
    /// Start a stroke here, then follow the move.
    Start([f32; 2]),
    /// Follow the move with the stroke.
    Follow,
    /// End the stroke.
    End,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    Armed { at: f64, pos: [f32; 2] },
    Drawing { last: f64 },
}

#[derive(Debug, Clone)]
pub struct TapDraw {
    state: State,
    arm_ms: f64,
    pause_ms: f64,
}

impl Default for TapDraw {
    fn default() -> Self {
        TapDraw::with_times(ARM_MS, PAUSE_MS)
    }
}

impl TapDraw {
    /// A move within [arm_ms] after a tap draws; a rest of [pause_ms] ends the stroke.
    pub fn with_times(arm_ms: f64, pause_ms: f64) -> Self {
        TapDraw { state: State::Idle, arm_ms, pause_ms }
    }

    /// New times; a tap or stroke under way goes on under them.
    pub fn set_times(&mut self, arm_ms: f64, pause_ms: f64) {
        self.arm_ms = arm_ms;
        self.pause_ms = pause_ms;
    }

    /// (arm, pause) in milliseconds.
    pub fn times(&self) -> (f64, f64) {
        (self.arm_ms, self.pause_ms)
    }

    /// Whether a stroke is being drawn without a button.
    pub fn drawing(&self) -> bool {
        matches!(self.state, State::Drawing { .. })
    }

    /// A tap (a click without a drag) at [pos].
    pub fn tap(&mut self, now: f64, pos: [f32; 2]) -> Step {
        let step = match self.state {
            State::Idle => Step::None,
            State::Armed { pos: old, .. } => Step::Dot(old),
            State::Drawing { .. } => Step::End,
        };
        self.state = State::Armed { at: now, pos };
        step
    }

    /// The pointer moved to [_pos] with no button down.
    pub fn moved(&mut self, now: f64, _pos: [f32; 2]) -> Step {
        match self.state {
            State::Armed { at, pos } if now - at <= self.arm_ms => {
                self.state = State::Drawing { last: now };
                Step::Start(pos)
            }
            State::Armed { pos, .. } => {
                self.state = State::Idle;
                Step::Dot(pos)
            }
            State::Drawing { .. } => {
                self.state = State::Drawing { last: now };
                Step::Follow
            }
            State::Idle => Step::None,
        }
    }

    /// Time passing with nothing happening.
    pub fn tick(&mut self, now: f64) -> Step {
        match self.state {
            State::Armed { at, pos } if now - at > self.arm_ms => {
                self.state = State::Idle;
                Step::Dot(pos)
            }
            State::Drawing { last } if now - last > self.pause_ms => {
                self.state = State::Idle;
                Step::End
            }
            _ => Step::None,
        }
    }

    /// A button went down: the ordinary drag takes over. A press right after a tap is the
    /// system's own tap-and-drag, so the tap leaves no dot.
    pub fn press(&mut self) -> Step {
        self.cancel()
    }

    /// Forget the tap, end the stroke (another tool, another note).
    pub fn cancel(&mut self) -> Step {
        let step = if self.drawing() { Step::End } else { Step::None };
        self.state = State::Idle;
        step
    }

    /// When [Self::tick] next has something to do.
    pub fn deadline(&self) -> Option<f64> {
        match self.state {
            State::Idle => None,
            State::Armed { at, .. } => Some(at + self.arm_ms),
            State::Drawing { last } => Some(last + self.pause_ms),
        }
    }
}
