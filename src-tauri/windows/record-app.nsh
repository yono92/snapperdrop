; 컴파일할 때만 동작한다. 설치를 실행하는 PC에는 Node나 빌드 경로가 필요 없다.
!macro NSIS_HOOK_PREINSTALL
  !execute '"$%SNAPPER_BUILD_NODE%" "$%SNAPPER_RECORD_APP%" "${MAINBINARYSRCPATH}"' = 0
!macroend
