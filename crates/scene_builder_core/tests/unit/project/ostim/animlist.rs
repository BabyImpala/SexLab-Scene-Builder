use super::*;

#[test]
fn lines_inside_the_pack_have_no_dotdot() {
    let body = "' comment\nb -Tn Idle_0 ..\\Pack\\Group\\Idle_0.hkx\nb -a,Tn Go_1 ..\\Pack\\Other\\Go_1.hkx\nb Plain_0 ..\\Pack\\Flat\\Plain_0.hkx\nb -Tn Top_0 Pack\\Top_0.hkx\n";

    let lines = listed_lines(body, "Pack");

    assert_eq!(lines.len(), 4);
    assert_eq!(
        lines[0],
        ListedLine {
            event: "Idle_0".into(),
            file: "Idle_0".into(),
            folder: "Group".into(),
            dir: "Group".into(),
            one_shot: false
        }
    );
    assert_eq!(
        lines[1],
        ListedLine {
            event: "Go_1".into(),
            file: "Go_1".into(),
            folder: "Other".into(),
            dir: "Other".into(),
            one_shot: true
        }
    );
    assert_eq!(lines[2].dir, "Flat");
    assert_eq!(lines[2].file, "Plain_0");
    assert_eq!(lines[3].dir, "Pack");
}

#[test]
fn lines_for_another_pack_keep_dotdot() {
    let body = "b -Tn Ext_0 ..\\Other\\Sub\\Ext_0.hkx\n";

    let lines = listed_lines(body, "Pack");

    assert_eq!(lines[0].folder, "");
    assert_eq!(lines[0].dir, "..\\Other\\Sub");
}

#[test]
fn list_name_is_the_fnis_name() {
    assert_eq!(default_list_name("Pack"), "FNIS_Pack_List.txt");
}

#[test]
fn file_name_can_differ_from_the_event() {
    let body = "b -Tn OStim2PStandingS2_1 OStim2P\\MF\\OStim2PStandingS1_1.hkx\n";

    let lines = listed_lines(body, "OStim");

    assert_eq!(lines[0].event, "OStim2PStandingS2_1");
    assert_eq!(lines[0].file, "OStim2PStandingS1_1");
}
