#!/bin/sh
set -eu

server &
server_pid=$!
trap 'kill "$server_pid" 2>/dev/null || true' TERM INT EXIT

nginx -c /etc/nginx/nginx.conf -g 'daemon off;' &
nginx_pid=$!
trap 'kill "$server_pid" "$nginx_pid" 2>/dev/null || true' TERM INT EXIT

while kill -0 "$server_pid" 2>/dev/null && kill -0 "$nginx_pid" 2>/dev/null; do
    sleep 1
done

kill "$server_pid" "$nginx_pid" 2>/dev/null || true
wait "$server_pid" 2>/dev/null || wait "$nginx_pid"
