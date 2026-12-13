# Sourced by build.sh and test.sh. On a normal machine this adds nothing. Behind an HTTPS proxy
# (HTTPS_PROXY set), the container shares the host network so it reaches the proxy, and gets
# the proxy settings; if the proxy re-signs TLS, set CA_BUNDLE=/path/to/ca.pem to trust it.
DOCKER_NET=()
if [ -n "${HTTPS_PROXY:-${https_proxy:-}}" ]; then
  p=${HTTPS_PROXY:-$https_proxy}
  DOCKER_NET+=(--network host -e "HTTPS_PROXY=$p" -e "https_proxy=$p" -e "HTTP_PROXY=$p" -e "http_proxy=$p"
               -e "NO_PROXY=${NO_PROXY:-${no_proxy:-}}" -e "no_proxy=${NO_PROXY:-${no_proxy:-}}")
fi
if [ -n "${CA_BUNDLE:-}" ]; then
  DOCKER_NET+=(-v "$(realpath "$CA_BUNDLE")":/etc/oc-ca.pem:ro -e SSL_CERT_FILE=/etc/oc-ca.pem
               -e CARGO_HTTP_CAINFO=/etc/oc-ca.pem -e CURL_CA_BUNDLE=/etc/oc-ca.pem)
fi
