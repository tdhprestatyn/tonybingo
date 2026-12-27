use macroquad::rand::ChooseRandom;

/// UK 90-ball style card: 3 rows x 9 columns, 5 numbers per row.
#[derive(Clone)]
pub struct Card {
    pub cells: [[Option<u8>; 9]; 3],
    pub marked: [[bool; 9]; 3],
}

fn col_range(c: usize) -> (u8, u8) {
    match c {
        0 => (1, 9),
        8 => (80, 90),
        _ => (c as u8 * 10, c as u8 * 10 + 9),
    }
}

fn col_of(n: u8) -> usize {
    (n as usize / 10).min(8)
}

impl Card {
    pub fn random() -> Self {
        loop {
            let mut used = [[false; 9]; 3];
            for row in used.iter_mut() {
                let mut cols: Vec<usize> = (0..9).collect();
                cols.shuffle();
                for &c in &cols[..5] {
                    row[c] = true;
                }
            }
            if !(0..9).all(|c| (0..3).any(|r| used[r][c])) {
                continue;
            }
            let mut cells = [[None; 9]; 3];
            for c in 0..9 {
                let (lo, hi) = col_range(c);
                let mut pool: Vec<u8> = (lo..=hi).collect();
                pool.shuffle();
                let rows: Vec<usize> = (0..3).filter(|&r| used[r][c]).collect();
                let mut nums = pool[..rows.len()].to_vec();
                nums.sort_unstable();
                for (i, &r) in rows.iter().enumerate() {
                    cells[r][c] = Some(nums[i]);
                }
            }
            return Card { cells, marked: [[false; 9]; 3] };
        }
    }

    pub fn position(&self, n: u8) -> Option<(usize, usize)> {
        let c = col_of(n);
        (0..3).find(|&r| self.cells[r][c] == Some(n)).map(|r| (r, c))
    }

    pub fn is_needed(&self, n: u8) -> bool {
        self.position(n).is_some_and(|(r, c)| !self.marked[r][c])
    }

    pub fn mark(&mut self, n: u8) -> Option<(usize, usize)> {
        let (r, c) = self.position(n)?;
        if self.marked[r][c] {
            return None;
        }
        self.marked[r][c] = true;
        Some((r, c))
    }

    pub fn row_complete(&self, r: usize) -> bool {
        (0..9).all(|c| self.cells[r][c].is_none() || self.marked[r][c])
    }

    pub fn lines(&self) -> usize {
        (0..3).filter(|&r| self.row_complete(r)).count()
    }

    pub fn lines_if_marked(&self, n: u8) -> usize {
        let mut c = self.clone();
        c.mark(n);
        c.lines()
    }
}
