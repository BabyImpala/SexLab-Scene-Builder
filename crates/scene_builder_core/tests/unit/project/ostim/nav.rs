use super::*;
use crate::project::package::Package;

#[test]
fn keeps_other_keys_and_round_trips() {
    let mut data = Map::new();
    data.insert("id".into(), "Node".into());
    let nav = StageNav {
        nav: IndexMap::new(),
        links: vec![ExternalLink {
            direction: Direction::Out,
            end: LinkEnd::Ostim("OStimChair".into()),
            button: Button {
                declared_by: DeclaredBy::Own,
                meta: Map::from_iter([("priority".to_string(), 2.into())]),
            },
        }],
    };

    nav.write(&mut data).unwrap();
    assert_eq!(StageNav::read(&data).unwrap(), nav);
    assert_eq!(data["id"], "Node");

    StageNav::default().write(&mut data).unwrap();
    assert_eq!(data.len(), 1);
}

#[test]
fn empty_data_is_not_serialized() {
    let json = serde_json::to_string(&Package::new()).unwrap();
    assert!(!json.contains("ostim"));
}
