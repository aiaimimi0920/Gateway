use super::*;

fn example() -> SingleClip<'static> {
    SingleClip {
        model: "abra_t2v_8s",
        seconds: 8,
        portrait: true,
        low_resolution: false,
    }
}

fn frame(rpc: &str, data: Value) -> String {
    json!([["wrb.fr", rpc, data.to_string(), null, null, null, "generic"]]).to_string()
}

#[test]
fn flow_web_video_draft_matches_magpie_business_fields() {
    // magpie-flow-video 38700c1, test.mjs:25–66, excluding the verification
    // extension. Fixed IDs make item order and batch placement observable.
    let project = Uuid::try_parse("11111111-2222-3333-4444-555555555555").unwrap();
    let ids = [
        Uuid::from_u128(10),
        Uuid::from_u128(11),
        Uuid::from_u128(12),
    ];
    let draft = example().draft(project, "a cat walks", ids);
    assert_eq!(
        draft,
        json!([
            [[
                [null, null, [[["a cat walks"]]]],
                "abra_t2v_8s",
                1,
                null,
                [
                    null,
                    null,
                    null,
                    null,
                    "00000000-0000-0000-0000-00000000000A",
                    "00000000-0000-0000-0000-00000000000B"
                ]
            ]],
            [
                null,
                22,
                null,
                null,
                null,
                "11111111-2222-3333-4444-555555555555"
            ],
            ["00000000-0000-0000-0000-00000000000C", 2]
        ])
    );
    let low = SingleClip {
        model: "abra_t2v_6s_360p",
        seconds: 6,
        portrait: false,
        low_resolution: true,
    };
    let prompt = "纸鸢 + \"海\" & café";
    let draft = low.draft(project, prompt, ids);
    assert_eq!(draft[0][0][0][2][0][0][0], prompt);
    assert_eq!(draft[0][0][1], "abra_t2v_6s_360p");
    assert_eq!(draft[0][0][2], 2);
    assert_eq!(
        &draft[0][0].as_array().unwrap()[5..],
        &[Value::Null, Value::Null, json!([4])]
    );
}

#[test]
fn flow_web_video_draft_requires_exact_quote_not_a_family_substitute() {
    let spec =
        json!({"mode":"text","resolution":"720p","durationSeconds":8,"orientations":["portrait"]});
    let variant = json!({"id":"abra_t2v_8s","credits":0,"videoSpec":spec});
    let catalog =
        json!({"available":"50","families":[{"kind":"video","enabled":true,"variants":[variant]}]});
    assert_eq!(example().quote(&catalog), Some(0));
    for (path, value) in [
        ("/families/0/enabled", json!(false)),
        ("/families/0/kind", json!("image")),
        ("/families/0/variants", json!([variant, variant])),
        ("/families/0/variants/0/id", json!("abra_t2v_6s")),
        ("/families/0/variants/0/credits", Value::Null),
        ("/families/0/variants/0/videoSpec/mode", json!("reference")),
        ("/families/0/variants/0/videoSpec/durationSeconds", json!(6)),
        (
            "/families/0/variants/0/videoSpec/orientations",
            json!(["landscape"]),
        ),
        ("/families/0/variants/0/videoSpec/resolution", json!("360p")),
    ] {
        let mut bad = catalog.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(example().quote(&bad).is_none(), "{path}");
    }
    let project = Uuid::new_v4();
    let summary = report(&catalog, project);
    assert_eq!(summary["cases"][1]["draftItems"], 1);
    assert!(summary["cases"][0]["draftItems"].is_null());
    assert!(!summary.to_string().contains(&project.to_string()));
    assert_eq!(summary["generationSubmitted"], false);
}

#[test]
fn flow_web_single_video_is_one_affordable_three_second_item() {
    let mut catalog = json!({"available":"9","families":[{"kind":"video","enabled":true,
        "variants":[{"id":SINGLE_MODEL,"credits":9,"videoSpec":{
        "mode":"text","resolution":"720p","durationSeconds":3,"orientations":["portrait"]}}]}]});
    let project = Uuid::new_v4();
    let (price, draft) = single(&catalog, project).unwrap();
    assert_eq!(price, 9);
    assert_eq!(draft[0].as_array().unwrap().len(), 1);
    assert_eq!(draft[0][0][1], "macaron_cookie_t2v_3s");
    assert_eq!(draft[1][5], project.to_string());
    assert!(single(&catalog, Uuid::nil()).is_none());
    catalog["available"] = json!("8");
    assert!(single(&catalog, project).is_none());
    catalog["available"] = json!("100");
    catalog["families"][0]["variants"][0]["credits"] = json!(10);
    assert!(single(&catalog, project).is_none());
}

#[test]
fn flow_web_video_summary_omits_foreign_rows_and_private_error_text() {
    let other = json!(["wrb.fr", "ignored", "private", null, null, [3, "private"]]);
    let row = json!([
        "wrb.fr",
        RPC,
        null,
        null,
        null,
        [7, "PUBLIC_ERROR_UNUSUAL_ACTIVITY private"]
    ]);
    let text = json!([other, row]).to_string();
    assert_eq!(
        rpc_summary(&text),
        Some(json!({"rpcStatus":7,"publicCode":null,"hasPayload":false}))
    );
    let error = Receipt::decode(Uuid::new_v4(), &text).unwrap_err();
    assert_eq!(error.code.as_deref(), Some("flow_web_unusual_activity"));
    assert!(!error.retryable);
    assert!(rpc_summary(&json!([other]).to_string()).is_none());
    assert!(rpc_summary(&json!([row, row]).to_string()).is_none());
}

#[test]
fn flow_web_video_receipt_cannot_claim_another_clients_clip() {
    let project = Uuid::new_v4();
    let p = project.to_string();
    let op = Uuid::new_v4();
    let media = Uuid::new_v4().to_string();
    let other = Uuid::new_v4().to_string();
    let row = json!([op.to_string(), p, media, 1]);
    let submit = frame(RPC, json!([null, null, null, [row]]));
    let receipt = Receipt::decode(project, &submit).unwrap();
    assert_eq!(receipt.operation, op);
    assert!(Receipt::decode(Uuid::new_v4(), &submit).is_err());
    assert!(Receipt::decode(project, &frame(RPC, json!([null, null, null, [row, row]]))).is_err());
    assert!(Receipt::decode(project, &frame(RPC, json!([null, [row], null, []]))).is_err());
    let refusal = json!([[
        "wrb.fr",
        RPC,
        null,
        null,
        null,
        [7, "PUBLIC_ERROR_UNUSUAL_ACTIVITY"]
    ]]);
    assert!(Receipt::decode(project, &refusal.to_string()).is_err());

    let clip = |id: &str, code: u8| {
        json!([
            id,
            p,
            null,
            null,
            null,
            [null, "private", null, null, null, null, null, null, [code]],
            null,
            [[id]]
        ])
    };
    let read = |rows: Value| {
        let text = frame("Zzl0ze", json!([null, [], rows]));
        serde_json::to_value(snapshot::decode(receipt.read_operation(), &text).unwrap()).unwrap()
    };
    let concurrent = clip(&other, 3);
    assert_eq!(receipt.status(&read(json!([concurrent]))), None);
    assert_eq!(
        receipt.status(&read(json!([clip(&op.to_string(), 3)]))),
        None
    );
    for (code, expected) in [
        (1, Some("running")),
        (4, Some("failed")),
        (3, Some("completed")),
        (99, None),
    ] {
        let listing = read(json!([concurrent, clip(&media, code)]));
        assert_eq!(receipt.status(&listing), expected);
    }
}
