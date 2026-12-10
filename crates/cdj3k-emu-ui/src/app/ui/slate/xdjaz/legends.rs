//! The legends printed on the XDJ-AZ's panel. Each legend is fitted to its ink
//! box, given in drawing units as left, top, right and bottom (see
//! [`super::layout`]).

/// A printed legend and the box its ink fills.
pub(super) struct Legend {
    pub text: &'static str,
    pub ink: [f32; 4],
}

const fn legend(text: &'static str, left: f32, top: f32, right: f32, bottom: f32) -> Legend {
    Legend {
        text,
        ink: [left, top, right, bottom],
    }
}

/// The legends of the left deck. The right deck repeats them
/// [`super::layout::DECK2_DX`] units to the right. The shared jog assembly
/// prints JOG FEEL, LIGHT and HEAVY.
pub(super) const DECK: [Legend; 31] = [
    legend("IN / CUE", 66.7, 668.7, 126.1, 680.7),
    legend("OUT", 199.9, 668.7, 233.5, 680.7),
    legend("RELOOP / EXIT", 307.9, 668.7, 413.5, 680.7),
    legend("DECK SELECT", 662.5, 668.7, 768.7, 680.7),
    legend("CUE/LOOP", 1021.3, 668.7, 1104.7, 680.7),
    legend("CALL", 1043.5, 687.9, 1082.5, 699.9),
    legend("DELETE", 1193.5, 668.7, 1251.7, 680.1),
    legend("MEMORY", 1280.5, 668.7, 1350.7, 680.7),
    legend("VINYL", 1292.5, 798.9, 1337.5, 810.3),
    legend("SPEED ADJUST", 1257.1, 815.1, 1373.5, 827.1),
    legend("BEAT", 137.5, 853.5, 177.1, 864.9),
    legend("LOOP", 136.3, 869.7, 178.3, 881.7),
    legend("BEAT", 137.5, 980.1, 177.1, 991.5),
    legend("JUMP", 135.1, 996.3, 178.3, 1008.3),
    legend("JOG MODE", 1272.7, 935.1, 1356.7, 947.1),
    legend("INST. DOUBLES", 1294.3, 1061.7, 1398.1, 1073.7),
    legend("SLIP", 80.5, 1131.9, 113.5, 1143.9),
    legend("PAD INFO DISPLAY", 101.5, 1521.9, 220.9, 1533.9),
    legend("TRACK SEARCH", 98.5, 1649.7, 218.5, 1661.7),
    legend("SEARCH", 127.3, 1762.5, 190.3, 1774.5),
    legend("CALL", 480.7, 1893.9, 520.3, 1905.9),
    legend("PAD MODE", 677.5, 1880.7, 758.5, 1892.7),
    legend("HOT CUE", 646.9, 2294.1, 713.5, 2306.1),
    legend("TEMPO", 1285.9, 1439.7, 1344.1, 1451.7),
    legend("±6/±10/±16/WIDE", 1269.7, 1457.1, 1368.7, 1466.7),
    legend("MASTER", 1283.5, 1548.9, 1347.1, 1560.9),
    legend("TEMPO", 1287.1, 1565.7, 1342.3, 1577.7),
    legend("TEMPO", 1127.5, 1908.3, 1182.7, 1920.3),
    legend("RESET", 1131.1, 1925.1, 1180.9, 1937.1),
    legend("0", 1240.9, 1977.3, 1248.7, 1989.3),
    legend("+", 1238.5, 2211.3, 1250.5, 2223.9),
];

/// The second functions printed in the boxes under the pad mode keys, and
/// DELETE in its box beside HOT CUE under the pads.
pub(super) const DECK_BOXED: [Legend; 5] = [
    legend("GATE CUE", 459.1, 1956.3, 521.5, 1965.9),
    legend("BEAT LOOP 2", 600.7, 1955.7, 681.7, 1965.9),
    legend("KEY SHIFT", 757.3, 1955.7, 822.7, 1965.3),
    legend("BEAT JUMP 2", 898.9, 1956.3, 981.1, 1965.9),
    legend("DELETE", 724.3, 2294.7, 778.9, 2305.5),
];

/// The legends of the leftmost channel strip, with the level meter's scale
/// left of it. The other strips repeat them
/// [`super::layout::CHANNEL_PITCH`] units apart.
pub(super) const CHANNEL: [Legend; 27] = [
    legend("TRIM", 1708.9, 924.3, 1754.5, 938.1),
    legend("−∞", 1683.1, 1028.1, 1708.9, 1037.7),
    legend("+9", 1756.9, 1025.7, 1778.5, 1037.7),
    legend("EQ/", 1662.1, 1055.1, 1690.3, 1068.3),
    legend("ISO", 1662.7, 1071.9, 1689.1, 1084.5),
    legend("HI", 1725.1, 1055.7, 1738.9, 1067.1),
    legend("−26", 1685.4, 1170.9, 1707.7, 1181.1),
    legend("+6", 1757.5, 1171.5, 1775.5, 1181.1),
    legend("MID", 1718.5, 1199.1, 1746.7, 1210.5),
    legend("−26", 1685.4, 1314.3, 1707.7, 1323.9),
    legend("+6", 1757.5, 1314.3, 1775.5, 1323.9),
    legend("LOW", 1715.5, 1341.3, 1749.7, 1353.3),
    legend("−26", 1685.4, 1457.1, 1707.7, 1466.7),
    legend("+6", 1757.5, 1457.1, 1775.5, 1466.7),
    legend("12", 1662.1, 1109.1, 1674.1, 1118.7),
    legend("9", 1663.9, 1139.7, 1669.9, 1148.7),
    legend("6", 1663.9, 1170.3, 1669.9, 1179.3),
    legend("0", 1663.9, 1230.9, 1669.9, 1240.5),
    legend("−3", 1660.7, 1261.5, 1671.7, 1271.1),
    legend("−6", 1660.7, 1292.1, 1671.7, 1301.1),
    legend("−9", 1660.7, 1322.7, 1671.7, 1331.7),
    legend("−12", 1660.7, 1352.7, 1678.3, 1362.3),
    legend("−15", 1660.7, 1383.3, 1678.9, 1392.3),
    legend("−24", 1660.7, 1413.9, 1678.3, 1422.9),
    legend("dB", 1663.9, 1429.5, 1677.1, 1437.3),
    legend("COLOR", 1699.3, 1510.5, 1764.7, 1525.5),
    legend("LOW", 1668.1, 1640.1, 1696.3, 1649.7),
];

/// The fader scale right of the leftmost strip, from 10 down to 0. The
/// scale repeats between each pair of strips.
pub(super) const FADER_SCALE: [Legend; 11] = [
    legend("HI", 1772.5, 1640.1, 1783.3, 1649.7),
    legend("10", 1825.3, 1839.9, 1840.3, 1850.7),
    legend("9", 1828.9, 1860.3, 1836.1, 1871.7),
    legend("8", 1828.9, 1881.3, 1836.1, 1892.1),
    legend("7", 1828.9, 1901.7, 1836.1, 1912.5),
    legend("6", 1828.9, 1922.1, 1836.1, 1933.5),
    legend("5", 1828.9, 1943.1, 1836.1, 1953.9),
    legend("4", 1828.9, 1963.5, 1836.1, 1974.3),
    legend("2", 1828.9, 2004.9, 1836.1, 2015.7),
    legend("1", 1829.5, 2025.3, 1834.3, 2036.1),
    legend("0", 1828.9, 2046.3, 1836.1, 2057.1),
];

/// The legends of the MIC and MASTER panels, the housing, the mixer's side
/// columns and the crossfader.
pub(super) const PANEL: [Legend; 94] = [
    legend("MIC", 727.9, 314.7, 765.7, 330.9),
    legend("LEVEL", 637.9, 338.7, 684.1, 350.1),
    legend("LOW", 801.7, 338.7, 833.5, 349.5),
    legend("MID", 951.1, 338.7, 977.5, 349.5),
    legend("HI", 1104.7, 338.7, 1117.3, 349.5),
    legend("LEVEL", 634.9, 472.5, 686.5, 485.1),
    legend("LOW", 801.7, 471.9, 833.5, 483.3),
    legend("MID", 951.1, 472.5, 977.5, 482.7),
    legend("HI", 1104.7, 472.5, 1117.3, 482.7),
    legend("CLIP", 548.5, 369.9, 577.3, 379.5),
    legend("SIGNAL", 538.9, 426.9, 586.9, 437.1),
    legend("CLIP", 548.5, 503.7, 577.3, 513.3),
    legend("SIGNAL", 538.9, 560.7, 586.9, 570.9),
    legend("−12", 765.6, 449.1, 791.5, 459.3),
    legend("−12", 912.3, 449.1, 938.5, 459.3),
    legend("−12", 1059.0, 449.1, 1084.9, 459.3),
    legend("−12", 766.1, 581.7, 792.1, 592.5),
    legend("−12", 912.3, 582.9, 938.5, 593.1),
    legend("−12", 1059.0, 582.9, 1084.9, 593.1),
    legend("+12", 837.1, 449.1, 859.9, 459.3),
    legend("+12", 983.5, 449.1, 1006.9, 459.3),
    legend("+12", 1130.5, 449.1, 1153.9, 459.9),
    legend("+12", 837.7, 581.7, 860.5, 592.5),
    legend("+12", 983.5, 582.9, 1006.9, 593.1),
    legend("+12", 1130.5, 582.9, 1153.9, 593.1),
    legend("−∞", 609.3, 441.3, 637.9, 452.1),
    legend("0", 684.7, 441.3, 691.9, 452.1),
    legend("−∞", 609.2, 574.5, 637.9, 585.3),
    legend("0", 684.7, 574.5, 691.9, 585.3),
    legend("PUSH", 348.1, 457.5, 385.9, 468.3),
    legend("TO TALK", 331.3, 471.9, 387.7, 482.7),
    legend("TALK", 417.7, 458.1, 454.3, 468.3),
    legend("OVER", 417.7, 471.9, 454.9, 482.7),
    legend("QUANTIZE", 1276.3, 427.5, 1353.7, 440.1),
    legend("1", 415.9, 381.9, 429.7, 414.9),
    legend("2", 411.1, 519.3, 433.9, 553.5),
    legend("MASTER", 3273.1, 314.1, 3357.7, 330.3),
    legend("LEVEL", 3066.1, 341.1, 3112.9, 352.5),
    legend("−∞", 3037.8, 441.3, 3066.1, 452.1),
    legend("+5dB", 3111.1, 440.1, 3146.5, 452.1),
    legend("L", 3175.9, 370.5, 3182.5, 380.1),
    legend("dB", 3170.5, 398.7, 3187.3, 408.3),
    legend("R", 3174.7, 427.5, 3182.5, 437.1),
    legend("LOW", 3213.7, 471.9, 3245.5, 482.7),
    legend("MID", 3357.7, 471.9, 3383.5, 482.7),
    legend("HI", 3504.7, 471.9, 3517.3, 482.7),
    legend("−26", 3179.0, 582.3, 3204.1, 593.1),
    legend("−26", 3319.6, 582.3, 3345.1, 593.1),
    legend("−26", 3460.3, 582.3, 3485.5, 593.1),
    legend("+6", 3255.1, 582.3, 3275.5, 593.1),
    legend("+6", 3395.5, 582.3, 3415.9, 593.1),
    legend("+6", 3535.9, 582.3, 3556.3, 593.1),
    legend("BOOTH", 3645.1, 451.5, 3705.1, 464.7),
    legend("LEVEL", 3649.3, 471.3, 3700.9, 483.9),
    legend("−∞", 3627.7, 577.5, 3656.5, 588.3),
    legend("0", 3699.7, 577.5, 3707.5, 588.9),
    legend("USB 1", 3833.5, 321.3, 3881.5, 335.1),
    legend("USB 2", 4037.5, 321.3, 4087.9, 335.1),
    legend("5 V", 3811.9, 341.7, 3830.5, 351.9),
    legend("1 A", 3851.5, 341.7, 3870.1, 351.3),
    legend("5 V", 4015.9, 341.7, 4034.5, 351.9),
    legend("1 A", 4055.5, 341.7, 4074.1, 351.3),
    legend("USB STOP", 3811.9, 492.9, 3888.7, 504.9),
    legend("USB STOP", 4015.9, 492.9, 4092.7, 504.9),
    legend("LOAD", 2674.3, 643.5, 2719.3, 655.5),
    legend("INST.DOUBLES", 2661.7, 828.3, 2748.1, 837.9),
    legend("MIXER", 1488.7, 924.3, 1552.9, 939.9),
    legend("SETTINGS", 1468.9, 947.7, 1571.5, 963.9),
    legend("SOUND COLOR FX", 1428.1, 1154.1, 1614.1, 1169.7),
    legend("PARAMETER", 1472.5, 1512.9, 1570.3, 1524.3),
    legend("MIN", 1468.9, 1634.1, 1491.1, 1643.1),
    legend("MAX", 1547.5, 1634.1, 1575.7, 1643.1),
    legend("HEADPHONES", 1449.1, 1687.5, 1593.1, 1703.7),
    legend("MIX", 1507.3, 1803.3, 1534.9, 1814.7),
    legend("CUE", 1465.9, 1917.9, 1491.7, 1928.1),
    legend("MASTER", 1549.9, 1917.9, 1601.5, 1928.1),
    legend("LEVEL", 1498.3, 1968.9, 1545.1, 1980.3),
    legend("−∞", 1466.1, 2082.3, 1491.7, 2091.9),
    legend("0", 1550.5, 2082.3, 1557.1, 2091.9),
    legend("XDJ-AZ", 1455.7, 2270.1, 1585.3, 2295.9),
    legend("‹A", 1828.9, 2229.3, 1861.3, 2247.9),
    legend("B›", 2209.9, 2229.3, 2239.9, 2247.9),
    legend("BEAT FX", 2573.5, 924.3, 2658.1, 939.9),
    legend("X-PAD", 2590.3, 955.5, 2639.5, 967.5),
    legend("BEAT", 2595.7, 1127.7, 2635.9, 1139.7),
    legend("AUTO/TAP", 2489.5, 1182.3, 2560.3, 1193.1),
    legend("FX QUANTIZE", 2661.7, 1182.3, 2751.7, 1193.7),
    legend("FX FREQUENCY", 2553.7, 1286.1, 2677.9, 1299.3),
    legend("CH SELECT", 2572.3, 1700.7, 2658.7, 1713.3),
    legend("TIME", 2596.9, 1802.7, 2634.1, 1814.7),
    legend("LEVEL / DEPTH", 2560.3, 1969.5, 2671.3, 1981.5),
    legend("MIN", 2565.1, 2082.3, 2587.3, 2091.9),
    legend("MAX", 2643.7, 2082.3, 2671.9, 2091.9),
    legend("ON / OFF", 2584.3, 2138.7, 2647.3, 2150.7),
];

/// The master level meter's scale, from -24 to CLIP. A cell of each row of
/// the meter sits over and under each step except CLIP.
pub(super) const MASTER_SCALE: [Legend; 12] = [
    legend("−24", 3194.9, 398.7, 3219.1, 408.3),
    legend("−18", 3228.4, 398.7, 3251.5, 408.3),
    legend("−15", 3263.4, 398.7, 3286.3, 408.3),
    legend("−12", 3296.2, 398.7, 3318.7, 408.3),
    legend("−9", 3329.0, 398.7, 3346.3, 408.3),
    legend("−6", 3363.9, 398.7, 3381.1, 408.3),
    legend("−3", 3396.0, 398.7, 3412.9, 408.3),
    legend("0", 3433.3, 398.7, 3439.9, 408.3),
    legend("3", 3466.3, 398.7, 3472.9, 408.3),
    legend("6", 3499.3, 398.7, 3505.9, 408.3),
    legend("9", 3532.3, 398.7, 3538.3, 408.3),
    legend("CLIP", 3554.5, 398.1, 3582.7, 408.3),
];

/// The BEAT FX effects round the effect knob, row by row from the top, the
/// left one of each row first.
pub(super) const FX_NAMES: [Legend; 14] = [
    legend("FLANGER", 2544.7, 1417.5, 2610.1, 1428.3),
    legend("PHASER", 2623.9, 1418.1, 2680.3, 1428.3),
    legend("REVERB", 2524.9, 1437.9, 2581.3, 1448.1),
    legend("FILTER", 2654.5, 1437.9, 2700.1, 1448.1),
    legend("HELIX", 2520.7, 1459.5, 2560.9, 1469.7),
    legend("TRIPLET FILTER", 2670.1, 1459.5, 2756.5, 1469.7),
    legend("SPIRAL", 2503.3, 1481.1, 2553.7, 1491.9),
    legend("TRANS", 2677.3, 1481.1, 2725.3, 1491.9),
    legend("PING PONG", 2476.3, 1505.1, 2554.3, 1515.9),
    legend("ROLL", 2677.9, 1505.1, 2714.5, 1515.9),
    legend("ECHO", 2523.7, 1526.1, 2562.7, 1536.9),
    legend("TRIPLET ROLL", 2670.1, 1526.7, 2748.1, 1537.5),
    legend("DELAY", 2533.9, 1548.3, 2578.9, 1558.5),
    legend("MOBIUS", 2653.9, 1547.7, 2709.7, 1558.5),
];

/// Bars and dots printed beside the left deck's legends, such as the dash
/// before CALL, as left, top, right and bottom.
pub(super) const DECK_MARKS: [[f32; 4]; 6] = [
    [460.9, 1897.5, 475.3, 1901.7],
    [85.3, 1526.1, 89.5, 1529.7],
    [92.5, 1526.1, 96.7, 1529.7],
    [1259.5, 1065.3, 1270.3, 1075.5],
    [1275.7, 1065.3, 1289.5, 1068.9],
    [1238.5, 1747.5, 1250.5, 1749.9],
];

/// Bars and dots printed beside the other legends.
pub(super) const PANEL_MARKS: [[f32; 4]; 13] = [
    [2645.5, 831.3, 2648.5, 834.3],
    [2651.5, 831.3, 2654.5, 834.3],
    [3789.7, 497.1, 3804.1, 501.3],
    [3993.7, 497.1, 4008.1, 501.3],
    [333.1, 461.1, 344.5, 464.7],
    [3833.5, 342.9, 3848.5, 344.7],
    [3833.5, 347.1, 3837.1, 348.9],
    [3839.5, 347.1, 3843.1, 348.9],
    [3844.9, 347.1, 3848.5, 348.9],
    [4037.5, 342.9, 4052.5, 344.7],
    [4037.5, 347.1, 4041.1, 348.9],
    [4043.5, 347.1, 4047.1, 348.9],
    [4048.9, 347.1, 4052.5, 348.9],
];
