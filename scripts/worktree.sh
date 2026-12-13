#!/usr/bin/env bash
set -euo pipefail
repo=$(realpath "$1"); dest=$2; branch=$3
 git -C "$repo" worktree add -b "$branch" "$dest"
