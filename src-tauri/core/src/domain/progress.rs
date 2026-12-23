//! Reads the `key=value` lines that FFmpeg writes with `-progress pipe:1`.

/// One finished block of progress lines.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Snapshot {
    /// Position in the output, in seconds.
    pub done_sec: f64,
    pub size_bytes: u64,
    pub frames: u64,
    /// 2.0 means twice as fast as playback.
    pub speed: Option<f32>,
}

#[derive(Debug, Default)]
pub struct ProgressParser {
    current: Snapshot,
}

impl ProgressParser {
    /// Takes one line and returns a snapshot when a block is complete.
    pub fn push(&mut self, line: &str) -> Option<Snapshot> {
        let (key, value) = line.split_once('=')?;
        let value = value.trim();
        match key.trim() {
            // "N/A" until the first frame is written.
            "out_time_us" => {
                let microseconds = value.parse::<f64>().unwrap_or(0.0);
                self.current.done_sec = (microseconds / 1_000_000.0).max(0.0);
            }
            "total_size" => self.current.size_bytes = value.parse().unwrap_or(0),
            "frame" => self.current.frames = value.parse().unwrap_or(0),
            "speed" => self.current.speed = value.trim_end_matches('x').trim().parse().ok(),
            "progress" => return Some(self.current),
            _ => {}
        }
        None
    }
}

/// The part of the progress bar that one FFmpeg run fills, in percent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub from: f32,
    pub to: f32,
}

impl Span {
    pub const WHOLE: Span = Span {
        from: 0.0,
        to: 100.0,
    };
    /// The first pass is quicker, because it writes nothing.
    pub const FIRST_PASS: Span = Span {
        from: 0.0,
        to: 40.0,
    };
    pub const SECOND_PASS: Span = Span {
        from: 40.0,
        to: 100.0,
    };

    /// Position on the whole progress bar.
    pub fn percent(&self, done_sec: f64, total_sec: f64) -> f32 {
        if total_sec <= 0.0 {
            return self.from;
        }
        let part = (done_sec / total_sec).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * part
    }

    /// Time left for the whole job, judged by how long this run has taken so far.
    /// `None` while it is too early to tell.
    pub fn eta_sec(&self, percent: f32, run_sec: f64) -> Option<u64> {
        let done = f64::from(percent - self.from);
        if done < 0.5 || run_sec < 1.0 {
            return None;
        }
        let left = f64::from(100.0 - percent);
        Some((run_sec / done * left).round() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(lines: &str) -> Vec<Snapshot> {
        let mut parser = ProgressParser::default();
        lines.lines().filter_map(|line| parser.push(line)).collect()
    }

    #[test]
    fn reads_a_block() {
        let blocks = read(
            "frame=123\nfps=45.60\nstream_0_0_q=28.0\nbitrate=1234.5kbits/s\ntotal_size=654321\n\
             out_time_us=4100000\nout_time_ms=4100000\nout_time=00:00:04.100000\ndup_frames=0\n\
             drop_frames=0\nspeed=1.52x\nprogress=continue",
        );
        assert_eq!(
            blocks,
            vec![Snapshot {
                done_sec: 4.1,
                size_bytes: 654_321,
                frames: 123,
                speed: Some(1.52),
            }]
        );
    }

    #[test]
    fn treats_missing_values_as_zero() {
        let blocks = read("total_size=N/A\nout_time_us=N/A\nspeed=N/A\nprogress=continue");
        assert_eq!(blocks, vec![Snapshot::default()]);
        let blocks = read("out_time_us=-9223372036854775807\nprogress=continue");
        assert_eq!(blocks[0].done_sec, 0.0);
    }

    #[test]
    fn ignores_incomplete_lines() {
        assert!(read("\nframe\nout_time_us=2000000\nprog").is_empty());
        let blocks = read("out_time_us=\nspeed=   2x\n=\nprogress=end");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].speed, Some(2.0));
    }

    #[test]
    fn later_blocks_replace_earlier_ones() {
        let blocks = read(
            "out_time_us=1000000\nprogress=continue\nout_time_us=2000000\nprogress=end\n",
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[1].done_sec, 2.0);
    }

    #[test]
    fn two_passes_share_the_bar() {
        assert_eq!(Span::WHOLE.percent(5.0, 10.0), 50.0);
        assert_eq!(Span::FIRST_PASS.percent(5.0, 10.0), 20.0);
        assert_eq!(Span::SECOND_PASS.percent(5.0, 10.0), 70.0);
        // The last frame can end slightly after the expected length.
        assert_eq!(Span::WHOLE.percent(10.2, 10.0), 100.0);
        assert_eq!(Span::WHOLE.percent(1.0, 0.0), 0.0);
    }

    #[test]
    fn time_left_covers_the_second_pass_too() {
        assert_eq!(Span::WHOLE.eta_sec(25.0, 10.0), Some(30));
        // 20% took 10 s, so the other 80% should take 40 s.
        assert_eq!(Span::FIRST_PASS.eta_sec(20.0, 10.0), Some(40));
        assert_eq!(Span::SECOND_PASS.eta_sec(70.0, 10.0), Some(10));
        assert_eq!(Span::WHOLE.eta_sec(0.1, 10.0), None);
        assert_eq!(Span::WHOLE.eta_sec(25.0, 0.5), None);
    }
}
