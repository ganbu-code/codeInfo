#!/bin/sh
# 把 codeInfo pre-commit 安装到目标仓库；已有 hook 会先备份。
set -eu

if [ "$#" -gt 0 ]; then
  root=$1
else
  root=$(git rev-parse --show-toplevel 2>/dev/null) || {
    printf '%s\n' '用法: install.sh [仓库路径]' >&2
    exit 1
  }
fi

if [ ! -d "$root/.git" ]; then
  printf '不是 Git 仓库: %s\n' "$root" >&2
  exit 1
fi

source_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
hook="$root/.git/hooks/pre-commit"

if [ -e "$hook" ] && ! grep -q 'codeInfo pre-commit' "$hook" 2>/dev/null; then
  backup="$hook.codeinfo-backup.$(date +%Y%m%d%H%M%S)"
  cp "$hook" "$backup"
  printf '已备份原 hook: %s\n' "$backup"
fi

install -m 0755 "$source_dir/pre-commit" "$hook"
printf '已安装 codeInfo pre-commit: %s\n' "$hook"
printf '默认只提示；设置 CODEINFO_HOOK_STRICT=1 可在高风险时阻断提交。\n'
