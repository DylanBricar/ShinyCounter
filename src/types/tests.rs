use super::*;

#[test]
fn total_count_saturates_instead_of_overflowing() {
    let mut preset = Preset::new("Overflow");
    preset.groups[0].count = u32::MAX;
    preset.groups.push(PickerGroup::new("Zone 2"));
    preset.groups[1].count = 1;

    assert_eq!(preset.total_count(), u32::MAX);
}

#[test]
fn duplicate_for_new_hunt_preserves_detection_but_resets_progress_and_output() {
    let mut preset = Preset::new("Original");
    preset.groups.push(PickerGroup::new("Zone 2"));
    preset.groups[0].count = 12;
    preset.groups[0].sessions.push(SessionRecord::default());
    preset.count = 12;
    preset.hits.push(HitRecord::default());
    preset.sessions.push(SessionRecord::default());
    preset.output_file = Some("counter.txt".into());
    preset.output_file_enabled = true;

    let copy = preset.duplicate_for_new_hunt();

    assert_eq!(copy.groups.len(), 2);
    assert_eq!(copy.groups[0].pickers.len(), preset.groups[0].pickers.len());
    assert!(copy.groups.iter().all(|group| group.count == 0));
    assert!(copy.groups.iter().all(|group| group.sessions.is_empty()));
    assert_eq!(copy.count, 0);
    assert!(copy.hits.is_empty());
    assert!(copy.sessions.is_empty());
    assert!(copy.output_file.is_none());
    assert!(!copy.output_file_enabled);
}
