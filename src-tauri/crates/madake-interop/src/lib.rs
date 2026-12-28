//! madake-interop: KiCad・DXF の読み込みと書き出し。`madake-core` が再公開する。

pub mod dxf;
pub mod kicad;

/// 文字の置き場所の共通の見本 (madake-baseのテストと画面側も使う) から、試験用のシートを作る。
#[cfg(test)]
mod label_fixture {
    use madake_base::model::Sheet;

    /// 5mm間隔の三相の配線で描いた、線番のある電動機の始動回路。
    pub fn motor_starter() -> Sheet {
        let all: serde_json::Value =
            serde_json::from_str(include_str!("../../madake-base/tests/fixtures/label_place_cases.json")).unwrap();
        let case = all["cases"].as_array().unwrap().iter().find(|c| c["name"] == "motor starter with wire numbers").unwrap();
        let mut sheet = all["sheet"].clone();
        sheet["name"] = case["name"].clone();
        let entities = case["entities"].as_array().unwrap();
        sheet["entities"] = entities.iter().map(|e| (e["id"].as_str().unwrap().to_string(), e.clone())).collect::<serde_json::Map<_, _>>().into();
        serde_json::from_value(sheet).unwrap()
    }
}
