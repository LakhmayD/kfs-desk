# KFS: при падении шага выводим хвост лога в публичную пометку (annotation),
# чтобы причину было видно без входа в GitHub.
KFS_LOG="${RUNNER_TEMP:-/tmp}/kfs-step-$$.log"
exec > >(tee -a "$KFS_LOG") 2>&1
_kfs_report() {
  rc=$?
  if [ "$rc" -ne 0 ]; then
    sleep 1
    msg=$(tail -n 80 "$KFS_LOG" | sed -e 's/\r//g' -e 's/%/%25/g' | awk '{printf "%s%%0A", $0}')
    echo "::error title=KFS step failed (rc=$rc)::$msg"
  fi
}
trap _kfs_report EXIT
