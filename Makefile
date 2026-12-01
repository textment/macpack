.PHONY: run app dist
run:
	cargo run -p macpack

# target/release/MacPack.app 생성 (Developer ID 인증서가 있으면 그걸로, 없으면 ad-hoc 서명. 공증 없음)
app:
	crates/app/bundle.sh

# 배포용 target/release/MacPack-<버전>.dmg (Developer ID 서명 + 공증). crates/app/dist.sh 머리말 참고
dist:
	crates/app/dist.sh
