# Sketchy 0.5.3

- **MILESEEY S50 laser input (untested on real hardware).** Tools > Connect now looks for MILESEEY S50 and S50C lasers as well as Leica DISTO. Pressing Measure enters the length in Standard or Continuous mode, like a DISTO. S50C support assumes that it sends the same messages as the S50. Check the first few lengths against the laser's screen before relying on them.
- If the laser does not appear, choose **Options > Hardware > Manual** discovery. Please report how it goes, S50C especially, on [issue 27](https://github.com/GarmonBz/Sketchy/issues/27).
- **Nearest Inch** is a new measurement rounding choice under Options > Hardware. It rounds to a real inch in metric sketches too.
- Reading Leica DISTO measurements is unchanged. The web version does not have laser input.
