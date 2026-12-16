# KFS: при падении шага выводим хвост лога в публичную пометку (annotation),
# чтобы причину было видно без входа в GitHub.
KFS_LOG="${RUNNER_TEMP:-/tmp}/kfs-step-$$.log"
exec > >(tee -a "$KFS_LOG") 2>&1
_kfs_report() {
  rc=$?
  if [ "$rc" -ne 0 ]; then
    sleep 1
    # Сначала сами ошибки компилятора (предупреждения забивают хвост лога), иначе хвост.
    src=$(grep -E -A14 '^error(\[|:)' "$KFS_LOG" | head -n 90)
    [ -n "$src" ] || src=$(tail -n 80 "$KFS_LOG")
    msg=$(printf '%s\n' "$src" | sed -e 's/\r//g' -e 's/%/%25/g' | awk '{printf "%s%%0A", $0}')
    echo "::error title=KFS step failed (rc=$rc)::$msg"
  fi
}
trap _kfs_report EXIT
