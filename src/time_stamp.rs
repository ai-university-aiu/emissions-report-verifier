// Define a function called time_stamp_parse with a text - Purpose: Read YYYY-MM-DD HH:MM:SS, with T and a final Z allowed, as seconds on one timeline
pub fn time_stamp_parse(text: &str) -> Option<i64> {
    // Drop one final Z - Purpose: It only says universal time
    let bytes = text.strip_suffix('Z').unwrap_or(text).as_bytes();
    // Conditional block: the length is fixed - Purpose: No other form is accepted
    if bytes.len() != 19 { return None; }
    // Loop block: check each position - Purpose: Digits and separators only
    for (position, byte) in bytes.iter().enumerate() {
        // Choose what the position may hold - Purpose: The fixed pattern
        let fits = match position { 4 | 7 => *byte == b'-', 10 => *byte == b' ' || *byte == b'T', 13 | 16 => *byte == b':', _ => byte.is_ascii_digit() };
        // Conditional block: wrong character - Purpose: Refuse
        if !fits { return None; }
    }
    // Define reading a number - Purpose: The digits were checked above
    let number = |from: usize, to: usize| bytes[from..to].iter().fold(0i64, |total, byte| total * 10 + i64::from(byte - b'0'));
    // Read the six parts - Purpose: Year to second
    let (year, month, day, hour, minute, second) = (number(0, 4), number(5, 7), number(8, 10), number(11, 13), number(14, 16), number(17, 19));
    // Decide leap years - Purpose: February differs
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    // Find the month length - Purpose: Refuse impossible days
    let length = match month { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 => if leap { 29 } else { 28 }, _ => return None };
    // Conditional block: out of range parts - Purpose: Refuse
    if day < 1 || day > length || hour > 23 || minute > 59 || second > 59 { return None; }
    // Shift the year to start in March - Purpose: Leap days then fall at the end
    let shifted = if month <= 2 { year - 1 } else { year };
    // Count days - Purpose: The standard civil calendar count
    let days = shifted * 365 + shifted.div_euclid(4) - shifted.div_euclid(100) + shifted.div_euclid(400) + (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    // Return seconds - Purpose: Only differences are used
    Some(days * 86400 + hour * 3600 + minute * 60 + second)
}
