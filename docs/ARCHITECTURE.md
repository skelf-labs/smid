# Architecture

Smid separates portable model understanding from target-specific execution.
**Default packages** are the reusable ecosystem surface; **`ops/`** packages
are optional lab automation ([ECOSYSTEM](ECOSYSTEM.md)).

```text
pinned HF checkpoint + workload contract
                 │
                 ▼
       ingest → typed normalized IR
                 │
                 ▼
      analysis → exact candidates / evidence
                 │
                 ▼
      selection → schedules + capabilities
                 │
                 ▼
       codegen → target payloads
                 │
                 ▼
 content-addressed `.smid` bundle
                 │
                 ▼
           Smid runtime
        (planned adapters)
```

## Bundle contract

The `.smid` archive is the deployment boundary: metadata, tokenizer / chat
assets, graph and weights, selected schedules, target code, optional runtime
policy, content hashes, and capability manifests. Readers fail closed on
unsupported schema or missing capabilities. A changed byte is a new artifact.

The native runtime consumes the archive and requires a schema-v1 capability
manifest that declares `native-openai`. A shared manifest shape for a vLLM
adapter exists; the adapter consumer is unfinished research. Say “planned
dual adapter,” not “vLLM-compatible today.”

## Crate ownership (default members)

| Layer | Crates | Responsibility |
|---|---|---|
| representation | `smid-ir`, `smid-ingest`, `smid-cache` | graph, tensors, archives, identity |
| decisions | `smid-analysis`, `smid-algorithms`, `smid-selection` | evidence, exact candidates |
| targets | `smid-codegen-cuda`, `smid-codegen-cpu` | generated payloads |
| execution | `smid-runtime` | load, schedule, serve |
| proof | `smid-eval`, `smid-bench`, `smid-component-tests` | tags, evidence, paired checks |

CPU codegen is a reference / test surface, not a product target.

## Lab packages (`ops/`, opt-in)

| Packages | Responsibility |
|---|---|
| `smid-storage`, `smid-orchestrate`, `vastai-client`, `smid-lab`, `xtask` | object store, campaigns, providers, paid reproduction CLI |

These remain Cargo workspace members but are **not** `default-members`. Do not
document them as the ecosystem API ([ADR 0019](adr/0019-library-ops-split.md)).

## Invariants

- Selected algorithms need an executable lowering; no silent fallback.
- Approximate candidates stay off unless an error budget is declared.
- Target identity includes SKU, workload, model revision, bundle / policy
  hashes, and source revision.
- Optional paid jobs keep per-job / session ceilings and explicit confirmation.

## Runtime HTTP Error Contract

Every non-2xx response from `smid-runtime` returns `application/json` with the OpenAI-style envelope:

```json
{
  "error": {
    "message": "human-readable description",
    "type": "invalid_request_error",
    "param": null,
    "code": null
  }
}
```

Stable `error.type` values:

| `error.type` | Status | Meaning |
| --- | --- | --- |
| `invalid_request_error` | `400` | Malformed JSON, missing/invalid fields, or unsupported request shape (including extractor rejections). |
| `model_input_error` | `400` | Chat-template rendering (e.g. `raise_exception`), prompt tokenization, or stop-string tokenization failure for the request. |
| `context_length_exceeded` | `400` | Prompt tokens plus requested completion budget exceed the model context limit. |
| `model_not_found` | `404` | Requested `model` does not match the loaded model id. |
| `not_found` | `404` | Unknown HTTP route. |
| `method_not_allowed` | `405` | HTTP method is not supported on a matched route (preserves `Allow`). |
| `server_overloaded` | `429` | Admission queue is full (`Retry-After: 1`). |
| `server_error` | `500` | Server-side inference failure (including missing completed request output). |

## Runtime Chat Completion Parameters

`POST /v1/chat/completions` on `smid-runtime` supports these request parameters:

| Parameter | Accepted values |
| --- | --- |
| `model` | Required. Must match the loaded model id. |
| `messages` | Required, at least one. Each has a `role` and a string `content`. |
| `stream` | `true` or `false` (default `false`). |
| `max_tokens` / `max_completion_tokens` | At least `1`. Defaults to the server's configured limit. |
| `temperature` | `0` to `2`. `0` (the default) is greedy decoding. |
| `top_p` | Greater than `0` and at most `1`. |
| `top_k` | At least `1`. |
| `stop` | One string or an array of 1 to 4 non-empty strings. |
| `seed` | Non-negative integer. |
| `stream_options` | An object such as `{"include_usage": true}`. |

`usage` is always sent on the last chunk of a successful stream, whether
`stream_options.include_usage` is `true`, `false` or absent. Other keys inside
`stream_options` have no effect.

### Rejected parameters

`smid-runtime` does not implement the OpenAI parameters below. Omitting one,
setting it to `null`, or sending the value that turns it off is accepted. Any
other value is rejected with `400`, `error.type` `invalid_request_error`,
`error.param` set to the parameter name and `error.code`
`unsupported_parameter`. A `stream_options` value that is not an object is
rejected the same way.

| Parameter | Accepted "off" value |
| --- | --- |
| `n` | `1` |
| `logprobs` | `false` |
| `top_logprobs` | `0` |
| `tools` | `[]` |
| `tool_choice` | `"none"` |
| `response_format` | `{"type": "text"}` |
| `presence_penalty` | `0` |
| `frequency_penalty` | `0` |
| `logit_bias` | `{}` |

### Unknown fields

Any top-level field not listed above, such as a vendor extension, is ignored.
This keeps clients that add their own fields working, and those fields do not
change generation. The server records the ignored field names in one
debug-level log event per request (enable it with `RUST_LOG=smid_runtime=debug`).
