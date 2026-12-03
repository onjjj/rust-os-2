//! змейка
use futures_util::task::AtomicWaker;
use pc_keyboard::{DecodedKey, KeyCode};

pub static TIMER: AtomicWaker = AtomicWaker::new();
const WIDTH: usize = 40;
const HEIGHT: usize = 17;
const CELLS: usize = WIDTH * HEIGHT;
const STEP: usize = 15;

pub struct Game {
    body: [u16; CELLS],
    head: usize,
    len: usize,
    food: Option<u16>,
    direction: (isize, isize),
    pending: Option<(isize, isize)>,
    deadline: usize,
    seed: usize,
    lost: bool,
}

impl Game {
    pub fn new(now: usize) -> Self {
        let mut body = [0; CELLS];
        body[..3].copy_from_slice(&[337, 338, 339]);
        let mut game = Self {
            body, head: 2, len: 3, food: None, direction: (1, 0), pending: None,
            deadline: now.wrapping_add(STEP), seed: now, lost: false,
        };
        game.place_food();
        game
    }

    fn cells(&self) -> impl Iterator<Item = u16> + '_ {
        (0..self.len).map(|offset| self.body[(self.head + CELLS - offset) % CELLS])
    }

    fn place_food(&mut self) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.food = (0..CELLS)
            .map(|i| ((i + self.seed % CELLS) % CELLS) as u16)
            .find(|cell| !self.cells().any(|occupied| occupied == *cell));
    }

    pub fn key(&mut self, key: Option<DecodedKey>) -> bool {
        use DecodedKey::{RawKey, Unicode};
        let turn = match key {
            Some(Unicode('\u{1b}') | RawKey(KeyCode::Escape)) => return true,
            Some(Unicode('a' | 'A') | RawKey(KeyCode::ArrowLeft)) => (-1, 0),
            Some(Unicode('d' | 'D') | RawKey(KeyCode::ArrowRight)) => (1, 0),
            Some(Unicode('w' | 'W') | RawKey(KeyCode::ArrowUp)) => (0, -1),
            Some(Unicode('s' | 'S') | RawKey(KeyCode::ArrowDown)) => (0, 1),
            _ => return false,
        };
        if self.pending.is_none() && turn != self.direction && turn != (-self.direction.0, -self.direction.1) {
            self.pending = Some(turn);
        }
        false
    }

    pub fn tick(&mut self, now: usize) -> bool {
        if self.lost || self.food.is_none() || (now.wrapping_sub(self.deadline) as isize) < 0 {
            return false;
        }
        self.deadline = now.wrapping_add(STEP);
        self.direction = self.pending.take().unwrap_or(self.direction);
        let head = self.body[self.head] as usize;
        let x = (head % WIDTH) as isize + self.direction.0;
        let y = (head / WIDTH) as isize + self.direction.1;
        if x < 0 || y < 0 || x >= WIDTH as isize || y >= HEIGHT as isize {
            self.lost = true;
            return true;
        }
        let cell = (y as usize * WIDTH + x as usize) as u16;
        let grow = self.food == Some(cell);
        if self.cells().take(self.len - usize::from(!grow)).any(|occupied| occupied == cell) {
            self.lost = true;
            return true;
        }
        self.head = (self.head + 1) % CELLS;
        self.body[self.head] = cell;
        if grow {
            self.len += 1;
            self.place_food();
        }
        true
    }

    pub fn draw(&self) {
        let status = if self.lost { "Game over" } else if self.food.is_none() { "You win" } else { "Snake" };
        crate::vga_buffer::game_screen(format_args!("{} | Score: {} | Arrows / WASD | Esc: exit", status, self.len - 3), |put| {
            for y in 0..HEIGHT + 2 {
                for x in 0..WIDTH + 2 {
                    let border = y == 0 || y == HEIGHT + 1 || x == 0 || x == WIDTH + 1;
                    put(y + 5, x + 19, if border { 0x0b23 } else { 0x0720 });
                }
            }
            if let Some(food) = self.food {
                put(food as usize / WIDTH + 6, food as usize % WIDTH + 20, 0x0c2a);
            }
            for (i, cell) in self.cells().enumerate() {
                put(cell as usize / WIDTH + 6, cell as usize % WIDTH + 20, if i == 0 { 0x0a40 } else { 0x0a6f });
            }
        });
    }
}
