// 릴리스에서 콘솔 창이 같이 뜨지 않게
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
  // 업데이트로 받은 파일이 실행되는지 옛 버전이 확인하는 중
  if std::env::args_os().nth(1).is_some_and(|a| a == modcube_update::PROBE) {
    return;
  }
  modcube_lib::run();
}
