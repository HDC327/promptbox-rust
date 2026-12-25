use super::*;
#[test] fn bank_roundtrip() {
    let src="# AI 提示词库\n\n## 开始前\n\n### [p01] 对齐目标\n<!-- prompt -->\n第一行\n## 标题也保留\n<!-- /prompt -->\n\n## 进行时\n\n### [p02] 优化\n<!-- prompt -->\n提速100倍\n<!-- /prompt -->\n\n## 完成后\n";
    let bank=parse(src).unwrap();
    assert_eq!(bank.len(),2);
    assert_eq!(bank[0].body,"第一行\n## 标题也保留");
    assert_eq!(bank[1].body,"提速100倍");
}
#[test] fn rejects_invalid_prompt() {assert!(parse("## 开始前\n### [p01] 空\n<!-- prompt -->\n<!-- /prompt -->").is_err());}
#[test] fn delayed_hide() {
    assert!(!should_hide(349,false,false,false));
    assert!(should_hide(350,false,false,false));
    assert!(!should_hide(1000,true,false,false));
    assert!(!should_hide(1000,false,true,false));
    assert!(!should_hide(1000,false,false,true));
}
#[test] fn stage_filter() {
    let src="## 开始前\n### [p1] A\n<!-- prompt -->\nA\n<!-- /prompt -->\n## 进行时\n### [p2] B\n<!-- prompt -->\nB\n<!-- /prompt -->\n## 完成后\n### [p3] C\n<!-- prompt -->\nC\n<!-- /prompt -->\n";
    let p=parse(src).unwrap();assert_eq!(p.iter().filter(|p|p.stage==1).count(),1);
}

#[test] fn flyout_centered_above_taskbar_and_clamped(){
 assert_eq!(flyout_position((1646,1401,1762,1431),(0,0,2560,1392),436,400),(1486,982));
 assert_eq!(flyout_position((5,1401,121,1431),(0,0,2560,1392),436,400),(10,982));
 assert_eq!(flyout_position((2450,1401,2560,1431),(0,0,2560,1392),436,400),(2114,982));
}
#[test] fn git_cache_retains_valid_content_on_invalid_response(){
 let dir=std::env::temp_dir().join(format!("promptbox-readonly-{}",unique_id()));fs::create_dir(&dir).unwrap();
 let first="## 开始前\n### [p1] A\n<!-- prompt -->\n原文\n<!-- /prompt -->\n";
 let next="## 完成后\n### [p2] B\n<!-- prompt -->\n新内容\n<!-- /prompt -->\n";
 let path=dir.join("PROMPTS.md");atomic(&path,first).unwrap();
 assert!(accept_remote(&dir,"bad").is_err());assert_eq!(fs::read_to_string(&path).unwrap(),first);
 assert_eq!(accept_remote(&dir,next).unwrap()[0].body,"新内容");assert_eq!(fs::read_to_string(&path).unwrap(),next);
 fs::remove_file(path).unwrap();fs::remove_dir(dir).unwrap();
}
#[test]fn fullscreen_overlay_does_not_hide_capsule(){
 assert_eq!(cover_policy(true,true,true),CoverMode::TopmostOverlay);
 assert_eq!(cover_policy(true,true,false),CoverMode::Fullscreen);
 assert_eq!(cover_policy(false,true,true),CoverMode::Normal);
 assert_eq!(cover_policy(true,false,true),CoverMode::Normal);
}
#[test]fn repository_config_is_readonly_and_validated(){
 assert_eq!(repo_endpoint("example/prompts").unwrap(),"repos/example/prompts/contents/PROMPTS.md?ref=main");
 assert!(repo_endpoint("example/prompts?token=secret").is_err());
 assert!(repo_endpoint("example/../prompts").is_err());
 assert!(repo_endpoint("https://example.com/prompts").is_err());
 assert!(repo_endpoint("example/prompts\nother/repo").is_err());
}