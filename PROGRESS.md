# OCL Lang Codex 기반 개발

## 1. 문제 정의

- IP-XACT SCR(Semantic Consistency Rules)을 안정적으로 검증할 방법이 필요했다.
- 수백 개 규칙을 하드코딩하면 구현/검증/유지보수 비용이 급격히 증가한다.
- 자체 DSL도 검토했지만 구현 난이도와 검증 비용이 유사하다고 판단했다.
- OCL이 가장 적합했으나, Eclipse OCL은 Java/Eclipse 플러그인/EMF 결합도가 높다.
- 결론: Eclipse OCL을 Rust로 포팅하고 동일 테스트 스위트로 검증.

## 2. 목표와 범위

- 목표: OCL 2.4를 순수 Rust로 구현하고 Eclipse OCL과 API/AST/동작을 맞춘다.
- 범위: Level 1(Core OCL 2.4)만 완료, Level 2/3은 진행하지 않음.
- 품질 기준: Eclipse OCL 컨포먼스 픽스처 100% 통과.
- 성능 목표: Eclipse OCL보다 느리지 않음(벤치/비교 스크립트 준비).
- 플랫폼: Rust + tree-sitter + roxmltree.

## 3. Codex 중심 개발 방식

- 계획 문서(AGENTS.md)를 단일 근거로 고정하고 Codex가 이를 따라 진행.
- Codex가 코드/문서 맵을 빠르게 훑고 구현 순서를 정렬.
- 구현 -> 테스트 -> 수정의 짧은 루프를 반복해 결정 비용을 최소화.

## 4. Codex 진행 단계

1) 파서 기반 구축 (tree-sitter 문법/생성/코퍼스 테스트)  
2) AST/오류 모델 고정  
3) 타입 시스템/환경 설계  
4) 평가기 확장 (표현식 -> 호출/조건/let -> iterator/iterate)  
5) 표준 라이브러리 보강 (컬렉션/Boolean)  
6) 컨포먼스 픽스처로 종료 조건 확인  
7) 문서/스크립트 정리로 마무리

## 5. 일반 개발 vs Codex

- 일반: 이슈/티켓 분리 -> 사람이 설계/구현 -> 사람 중심 리뷰/테스트.
- Codex: 계획 문서 1개 기준 -> 구현/검증 루프 반복 -> 테스트가 종료 기준.
- 일반: 우선순위가 분산되기 쉬움.
- Codex: 계획 순서를 그대로 따라 병목을 줄임.

## 6. Codex 사용 전/후 예시

- 파서 오류 재현  
  - 일반: 입력/출력 수집 -> 수동 재현 반복.  
  - Codex: 코퍼스 테스트로 즉시 재현 -> 문법/AST 연쇄 수정.
- 평가 규칙 확장  
  - 일반: 스펙 확인 -> 구현 -> 테스트 작성.  
  - Codex: 계획 단계 기준으로 구현 -> 컨포먼스 픽스처로 종료.
- API 정합성  
  - 일반: 문서와 구현 불일치 가능.  
  - Codex: 계획 문서를 단일 소스로 유지.

## 7. 결과물 구성

- 코어 라이브러리: `crates/ocl` (파서/AST/타입/평가/stdlib).
- 문법/파서: `crates/tree-sitter-ocl` (grammar/bindings/parser).
- 도구/예제: `crates/ocl/src/bin`, `crates/ocl/examples`, `scripts/`.
- 테스트/벤치: `tests/conformance/`, `benchmarks/`.

## 8. 규모와 성과

- 코드량(LOC)
  - 코어 라이브러리(`crates/ocl/src`, bin 제외): 7,527줄.
  - CLI 도구(`crates/ocl/src/bin`): 911줄.
  - 예제(`crates/ocl/examples`): 536줄.
  - tree-sitter Rust 바인딩(`crates/tree-sitter-ocl`): 58줄.
  - tree-sitter 문법(`crates/tree-sitter-ocl/grammar.js`): 481줄.
  - 생성 파서(`crates/tree-sitter-ocl/src/parser.c`): 18,393줄(생성물).
- 테스트 통과
  - Eclipse OCL 컨포먼스 픽스처: 1,983/1,983 통과.
  - tree-sitter 코퍼스 테스트: 51 케이스.

## 9. 실제 일정

- 2026-01-12: 계획 수립 + 핵심 구현(파서/AST/타입/평가/stdlib).
- 2026-01-13: 컨포먼스/툴링 확장 + 문서/릴리즈 정리.
- 2026-01-14: CLI/경로 정리.
- 전체 기간: 3일 (커밋 단위 기준으로 일부 단계는 겹침).
