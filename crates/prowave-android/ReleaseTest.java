package com.prowave.studio;
import org.json.JSONArray;
class ReleaseTest {
    public static void main(String[] args) throws Exception {
        String asset = "{name:'ProTrack-universal.apk',state:'uploaded'}";
        JSONArray releases = new JSONArray("[{tag_name:'v1.0.0',assets:[]},"
            + "{tag_name:'v0.11.0',draft:true,assets:[" + asset + "]},"
            + "{tag_name:'v0.10.0',assets:[" + asset + "]},"
            + "{tag_name:'v0.9.0',assets:[" + asset + "]}]");
        if (!"v0.10.0".equals(ProWaveActivity.latest(releases, 3003))) throw new AssertionError();
        if (ProWaveActivity.latest(releases, 10000) != null) throw new AssertionError();
    }
}
