//! A root flush written down on the title's thread and bound later by the thread that translates its list
//! (`crate::list` under `LARP_DEFER_LISTS`).
//!
//! What the flush names is read while it is made: the title's objects, the material bound on its thread, the sizes its
//! setters noted there and the context's root values. Only the table memory is written later, and that belongs to the
//! command buffer the list is part of, as it does for every other deferred list call.
//!
//! The words: compute, the four tables as the flush gave them, three runs of (first, count), (address, size) for each
//! view, the constants, then for each filled table which 64-row words name rows, those words and the rows.

use super::*;

const RUN_HEADS: usize = 1 + 4 * TABLES;
const RUN_WORDS: usize = RUN_HEADS + 3;
const ROW_WORDS: usize = size_of::<[u32; 8]>() / 8;
const NAMED_WORDS: usize = ORDINALS / 64;

/// The identity heap a flush recorded under `pipeline` and `heap` will be emitted for, if it can be written down.
pub(crate) fn recordable(pipeline: This, heap: usize) -> Option<&'static IdentityHeap> {
    if crate::perf_flags::pc_material_verify() || !pipeline_is_pc(pipeline) {
        return None;
    }
    super::super::identity_of(heap).map(|(_, pc)| pc)
}

/// Appends one flush to `out`.
///
/// # Safety
/// As [`State::native_flush`].
pub(crate) unsafe fn record(words: &[usize; FLUSH_WORDS], pc: &IdentityHeap, out: &mut Vec<u64>) {
    let compute = words[0] & COMPUTE != 0;
    out.push(u64::from(compute));
    out.extend(words[TABLES_AT..RUNS_AT].iter().map(|&word| word as u64));
    let runs = words[RUNS_AT..].as_chunks::<3>().0;
    out.extend(runs.iter().map(|&[first, _, count]| first as u64 | (count as u64) << 32));
    for (uav, &[first, values, count]) in [false, true].into_iter().zip(runs) {
        for i in 0..count {
            let address = unsafe { (values as *const u64).add(i).read_unaligned() };
            out.extend([address, crate::list::root_view_size(compute, uav, (first + i) as u32, address)]);
        }
    }
    let [_, values, count] = runs[2];
    for i in (0..count).step_by(2) {
        let word = |i: usize| if i < count { unsafe { (values as *const u32).add(i).read_unaligned() } } else { 0 };
        out.push(u64::from(word(i)) | u64::from(word(i + 1)) << 32);
    }
    let source = Source::of(words, pc);
    FILLED.with_borrow_mut(|table| {
        for &[head, layout, ..] in words[TABLES_AT..RUNS_AT].as_chunks::<4>().0 {
            if head >> 8 == TABLE_FILLED {
                let entries = unsafe { table.fill(&source, layout) };
                table.store(entries, out);
            }
        }
    });
}

thread_local! {
    static FILLED: std::cell::RefCell<Frozen> = std::cell::RefCell::new(Frozen::default());
}

fn row_words(row: &[u32; 8]) -> [u64; ROW_WORDS] {
    std::array::from_fn(|i| u64::from(row[2 * i]) | u64::from(row[2 * i + 1]) << 32)
}

fn words_row(words: &[u64; ROW_WORDS]) -> [u32; 8] {
    std::array::from_fn(|i| (words[i / 2] >> (32 * (i % 2))) as u32)
}

impl Frozen {
    fn store(&self, entries: usize, out: &mut Vec<u64>) {
        let used = self.named.iter().enumerate().fold(0u64, |used, (at, &word)| used | u64::from(word != 0) << at);
        out.push(used | (entries as u64) << 32);
        out.extend(self.named.iter().filter(|&&word| word != 0));
        for row in rows_of(&self.named) {
            out.extend(row_words(&self.rows[row]));
        }
    }

    /// Takes the rows of the next filled table off `words`; its entry count.
    fn load(&mut self, words: &mut &[u64]) -> usize {
        let head = take(words, 1)[0];
        self.named = [0; NAMED_WORDS];
        for (at, named) in self.named.iter_mut().enumerate() {
            if head >> at & 1 != 0 {
                *named = take(words, 1)[0];
            }
        }
        let named = self.named;
        for row in rows_of(&named) {
            if self.rows.len() <= row {
                self.rows.resize(row + 1, [0; 8]);
            }
            self.rows[row] = words_row(take(words, ROW_WORDS).as_array().unwrap());
        }
        (head >> 32) as usize
    }
}

fn rows_of(named: &[u64; NAMED_WORDS]) -> impl Iterator<Item = usize> {
    named.iter().enumerate().flat_map(|(at, &word)| {
        std::iter::successors((word != 0).then_some(word), |&left| Some(left & (left - 1)).filter(|&left| left != 0))
            .map(move |left| at * 64 + left.trailing_zeros() as usize)
    })
}

fn take<'a>(words: &mut &'a [u64], count: usize) -> &'a [u64] {
    let (taken, rest) = words.split_at(count);
    *words = rest;
    taken
}

impl State {
    /// Binds what [`record`] wrote down.
    ///
    /// # Safety
    /// The list the words were recorded for has not been given back by the title, so its table memory is still its own.
    pub(crate) unsafe fn native_flush_recorded(&mut self, words: &[u64]) {
        let compute = words[0] & COMPUTE as u64 != 0;
        let tables: [[usize; 4]; TABLES] = std::array::from_fn(|at| std::array::from_fn(|i| words[1 + 4 * at + i] as usize));
        let [srvs, uavs, constants]: [(u32, usize); 3] =
            std::array::from_fn(|at| (words[RUN_HEADS + at] as u32, (words[RUN_HEADS + at] >> 32) as usize));
        let mut rest = &words[RUN_WORDS..];
        let views = take(&mut rest, 2 * (srvs.1 + uavs.1));
        let values = take(&mut rest, constants.1.div_ceil(2));
        if self.native_pipeline_is_pc() && self.pc_heap().is_some() {
            self.stage_tables(compute, false, &tables, |table, _| table.load(&mut rest));
            self.bind_staged(compute, &tables);
        } else {
            // Nothing can be staged any more: the rows go where the title would have written them.
            let mut table = Frozen::default();
            for [head, layout, handle, space] in tables {
                let (root, mode) = ((head & 0xFF) as u32, head >> 8);
                match mode {
                    TABLE_KEPT | TABLE_PERSISTENT => self.set_table_noted(compute, root, handle as u64, None),
                    TABLE_FILLED => {
                        table.load(&mut rest);
                        table.space = space as u64;
                        table.unwritten.set(true);
                        table.write();
                        self.set_table_noted(compute, root, handle as u64, Some(layout as u64));
                    }
                    _ => {}
                }
            }
        }
        let slots = (srvs.0..srvs.0 + srvs.1 as u32).chain(uavs.0..uavs.0 + uavs.1 as u32);
        for (slot, &[address, size]) in slots.zip(views.as_chunks::<2>().0) {
            self.set_view(compute, slot, address, size);
        }
        if constants.1 != 0 {
            // SAFETY: `values` holds the constants two to a word, in order.
            let values = unsafe { std::slice::from_raw_parts(values.as_ptr().cast::<u32>(), constants.1) };
            self.set_constants(compute, constants.0, values, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filled_table_comes_back_with_every_named_row_and_no_other() {
        let mut table = Frozen { rows: vec![[0; 8]; 1000], ..Frozen::default() };
        let named = [0usize, 5, 63, 64, 700, 999];
        for (nth, &row) in named.iter().enumerate() {
            table.named[row / 64] |= 1 << (row % 64);
            table.rows[row] = std::array::from_fn(|i| (nth * 8 + i) as u32 + 1);
        }
        table.rows[6] = [9; 8];
        let mut words = Vec::new();
        table.store(7, &mut words);
        table.store(2, &mut words);
        // One loaded over a table that named other rows before.
        let mut back = Frozen { named: [u64::MAX; NAMED_WORDS], rows: vec![[3; 8]; 2], ..Frozen::default() };
        let mut left = &words[..];
        assert_eq!(back.load(&mut left), 7);
        for row in 0..ORDINALS as u32 {
            assert_eq!(back.row(row), table.row(row), "row {row}");
        }
        assert_eq!(rows_of(&back.named).collect::<Vec<_>>(), named);
        assert_eq!(Frozen::default().load(&mut left), 2);
        assert!(left.is_empty());
    }
}
