#!/usr/bin/env bash
cd "$(dirname "$0")"
jq -c '[.[].queries[] | {(.name): .records}] | add' t13_tools.json > t13_allq.json
: > t13_examples.jsonl
n=0; bad=0
while IFS= read -r line; do
  n=$((n+1))
  q="${line%% @@ *}"; rest="${line#* @@ }"
  props="${rest%% @@ *}"; rest="${rest#* @@ }"
  qs="${rest%% @@ *}"; filt="${rest#* @@ }"
  schema=$(echo "$props" | jq -Rc 'split(",") | map(split(":")) | {type:"object",properties:(map({(.[0]): (if .[1]=="date" then {type:"string",description:"AAAA-MM-DD"} elif .[1]=="array" then {type:"array",items:{type:"string"}} else {type:.[1]} end)})|add), required:map(.[0])}')
  if [ "$qs" = "-" ]; then
    jq -nc --arg q "$q" --argjson s "$schema" '{question:$q,schema:$s,queries:[],filter:null}' >> t13_examples.jsonl
    echo "$n OK(unans) $q"; continue
  fi
  qjson=$(echo "$qs" | jq -Rc 'split(",")')
  input=$(jq -c --argjson k "$qjson" 'with_entries(select(.key as $x | $k | index($x)))' t13_allq.json)
  out=$(echo "$input" | jq -c "$filt" 2>&1) || { echo "$n FAIL $q :: $out"; bad=$((bad+1)); continue; }
  chk=$(echo "$out" | jq -c --argjson s "$schema" 'type=="object" and (keys|sort)==($s.required|sort) and ([.[]|select(.==null)]|length)==0' 2>&1)
  if [ "$chk" != "true" ]; then echo "$n BADSHAPE $q :: $out"; bad=$((bad+1)); continue; fi
  echo "$n $q => $out"
  jq -nc --arg q "$q" --argjson s "$schema" --argjson qs "$qjson" --arg f "$filt" '{question:$q,schema:$s,queries:$qs,filter:$f}' >> t13_examples.jsonl
done < t13_src.txt
echo BAD=$bad
