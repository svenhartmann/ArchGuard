use super::service_datastore_tns::*;

#[test]
fn descriptor_reads_host_port_and_service_ignoring_credentials() {
    let r = descriptor(
        "(DESCRIPTION=\n (ADDRESS=(PROTOCOL=TCP)(HOST=Db1)(PORT=1521))\n (CONNECT_DATA=(SERVICE_NAME=svc)(PASSWORD=x)))",
    )
    .unwrap();
    assert_eq!(r.hosts, ["Db1"]);
    assert_eq!(r.port, Some(1521));
    assert_eq!(r.name.as_deref(), Some("svc"));
}

#[test]
fn every_address_is_listed() {
    let r = descriptor(
        "(DESCRIPTION=(ADDRESS_LIST=(ADDRESS=(HOST=a)(PORT=1))(ADDRESS=(HOST=b)(PORT=1))))",
    )
    .unwrap();
    assert_eq!(r.hosts, ["a", "b"]);
}

#[test]
fn broken_nested_and_deep_input_is_an_error_not_a_panic() {
    for bad in [
        "",
        "(DESCRIPTION=(HOST=h)",
        "(DESCRIPTION=(HOST=h)))",
        "DESCRIPTION",
        "(A=(B=",
        "(A=x(B=y))",
    ] {
        assert!(descriptor(bad).is_err(), "{bad}");
    }
    let deep = format!("(DESCRIPTION={}x{})", "(A=".repeat(100), ")".repeat(100));
    assert!(descriptor(&deep).is_err());
}

#[test]
fn entries_are_case_insensitive_and_skip_comments() {
    let (map, broken) = entries(
        "# c\nA.World, B =\n (DESCRIPTION=(ADDRESS=(HOST=h)(PORT=1)))\n\nC=(DESCRIPTION=(HOST=x))\n",
    );
    assert!(broken.is_empty());
    assert!(map.contains_key("a.world") && map.contains_key("b") && map.contains_key("c"));
}
