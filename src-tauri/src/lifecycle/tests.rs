#[test]
fn native_power_monitor_starts() {
    let power = rightkit_power::Power::spawn(|| {});
    assert!(power.is_reading());
}
