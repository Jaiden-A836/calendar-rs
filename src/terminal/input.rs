#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    None,
    Quit,
    Cancel,
    NewEvent,
    EditEvent,
    DeleteEvent,
    Search,
    Save,
    ViewMonth,
    ViewWeek,
    ViewDay,
    Prev,
    Next,
    Up,
    Down,
    Confirm,
    NextField,
    PrevField,
    MoveEventLeft,
    MoveEventRight,
    Dismiss,
    Sync,
    Today,
    ToggleAllDay,
    Char(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent {
    None,
    Key(KeyAction),
    MouseClick { x: u16, y: u16 },
    Scroll { lines: i32 },
    Resize { width: u16, height: u16 },
}
